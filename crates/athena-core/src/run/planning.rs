//! Job planning: the planner and critic rounds, the plan record and the planning tool grant (design §3.4).

use super::*;
use athena_context::briefs::{CallSite, CallerList, FunctionCallers};
use std::collections::{BTreeMap, BTreeSet};
use syn::visit::Visit;

/// How many call sites of one function are put in the brief.
const CALL_SITES_SHOWN: usize = 4;
/// How many callers of a shown site's enclosing function are listed under it.
const REACHED_FROM_SHOWN: usize = 3;
/// How many blobs one `cat-file --batch` call reads, so that only a few megabytes of source are held at once.
const BLOB_CHUNK: usize = 200;

/// One call found by name in a source file.
#[derive(Debug)]
struct Call {
    name: String,
    line: u32,
    /// The call is in test code.
    test: bool,
    /// The innermost function that contains the call; `None` outside any function.
    in_function: Option<String>,
}

/// One call site of a function in the snapshot's index: the file and the call's details.
struct Site {
    path: String,
    line: u32,
    test: bool,
    in_function: Option<String>,
}

/// What one Rust source file declares and calls, found by parsing it. Root cause of the scan: the planner
/// brief gave no computed callers of the functions in the deliverable files, only prose, and then call
/// sites without the enclosing function, so mode paths were skipped (see
/// `athena_context::briefs::CallSite`).
#[derive(Default)]
struct SourceScan {
    /// Functions declared outside test code: name and the line of the name.
    functions: Vec<(String, u32)>,
    /// Calls by name, each with its line, whether it is in test code and its enclosing function. Root
    /// cause: the planner saw call sites without the enclosing function that contains them (for example
    /// `drain_concurrent`, reached by `[parallel] max_concurrency`), so mode paths were skipped; the scan
    /// now records it.
    calls: Vec<Call>,
    /// How many enclosing test items the visitor is inside.
    in_test: usize,
    /// The names of the functions the visitor is inside, outermost first.
    fns: Vec<String>,
}

impl SourceScan {
    fn note_call(&mut self, name: &syn::Ident) {
        let line = name.span().start().line as u32;
        self.calls.push(Call {
            name: name.to_string(),
            line,
            test: self.in_test > 0,
            in_function: self.fns.last().cloned(),
        });
    }

    fn note_fn(&mut self, attrs: &[syn::Attribute], sig: &syn::Signature) {
        if self.in_test == 0 && !crate::code_health::is_test_fn(attrs) {
            let line = sig.ident.span().start().line as u32;
            self.functions.push((sig.ident.to_string(), line));
        }
    }

    /// Every identifier directly followed by a parenthesis group, in a macro's tokens. An identifier after
    /// `fn` or `$` is a declaration or a macro variable, not a call.
    fn walk_tokens(&mut self, tokens: proc_macro2::TokenStream) {
        use proc_macro2::{Delimiter, TokenTree};
        let (mut before, mut prev): (Option<TokenTree>, Option<TokenTree>) = (None, None);
        for tree in tokens {
            if let TokenTree::Group(group) = &tree {
                if group.delimiter() == Delimiter::Parenthesis
                    && let Some(TokenTree::Ident(name)) = &prev
                {
                    let declared = match &before {
                        Some(TokenTree::Ident(word)) => word == "fn",
                        Some(TokenTree::Punct(p)) => p.as_char() == '$',
                        _ => false,
                    };
                    if !declared {
                        self.note_call(name);
                    }
                }
                self.walk_tokens(group.stream());
            }
            before = prev.take();
            prev = Some(tree);
        }
    }
}

impl<'ast> Visit<'ast> for SourceScan {
    fn visit_item_mod(&mut self, m: &'ast syn::ItemMod) {
        let test = crate::code_health::is_cfg_test(&m.attrs);
        self.in_test += usize::from(test);
        syn::visit::visit_item_mod(self, m);
        self.in_test -= usize::from(test);
    }

    fn visit_item_impl(&mut self, i: &'ast syn::ItemImpl) {
        let test = crate::code_health::is_cfg_test(&i.attrs);
        self.in_test += usize::from(test);
        syn::visit::visit_item_impl(self, i);
        self.in_test -= usize::from(test);
    }

    fn visit_item_fn(&mut self, f: &'ast syn::ItemFn) {
        self.note_fn(&f.attrs, &f.sig);
        let test = crate::code_health::is_test_fn(&f.attrs);
        self.in_test += usize::from(test);
        self.fns.push(f.sig.ident.to_string());
        syn::visit::visit_item_fn(self, f);
        self.fns.pop();
        self.in_test -= usize::from(test);
    }

    fn visit_impl_item_fn(&mut self, f: &'ast syn::ImplItemFn) {
        self.note_fn(&f.attrs, &f.sig);
        let test = crate::code_health::is_test_fn(&f.attrs);
        self.in_test += usize::from(test);
        self.fns.push(f.sig.ident.to_string());
        syn::visit::visit_impl_item_fn(self, f);
        self.fns.pop();
        self.in_test -= usize::from(test);
    }

    fn visit_trait_item_fn(&mut self, f: &'ast syn::TraitItemFn) {
        self.note_fn(&f.attrs, &f.sig);
        let test = crate::code_health::is_test_fn(&f.attrs);
        self.in_test += usize::from(test);
        self.fns.push(f.sig.ident.to_string());
        syn::visit::visit_trait_item_fn(self, f);
        self.fns.pop();
        self.in_test -= usize::from(test);
    }

    fn visit_expr_call(&mut self, c: &'ast syn::ExprCall) {
        if let syn::Expr::Path(p) = &*c.func
            && let Some(last) = p.path.segments.last()
        {
            self.note_call(&last.ident);
        }
        syn::visit::visit_expr_call(self, c);
    }

    fn visit_expr_method_call(&mut self, c: &'ast syn::ExprMethodCall) {
        self.note_call(&c.method);
        syn::visit::visit_expr_method_call(self, c);
    }

    fn visit_macro(&mut self, m: &'ast syn::Macro) {
        if !m.path.is_ident("macro_rules") {
            self.walk_tokens(m.tokens.clone());
        }
    }
}

/// Parses Rust source and lists its functions and calls; `None` when it does not parse.
fn scan_source(text: &str) -> Option<SourceScan> {
    let file = syn::parse_file(text).ok()?;
    let mut scan = SourceScan::default();
    scan.visit_file(&file);
    Some(scan)
}

impl Athena {
    /// What the planner is told about each deliverable in the base snapshot `treeish`: whether it exists, its
    /// size, and, for an existing Rust file, the callers of its functions in the other Rust files of the
    /// snapshot. Root cause: the planner brief gave no computed list of callers for the functions in the
    /// deliverable files, only prose, so plans skipped adjacent paths such as `[parallel] max_concurrency`
    /// into landing. The list is a textual name search (parsed, so strings and comments do not count) and
    /// approximate; the brief says so. It reads git only, so nothing is written and jobs planning side by
    /// side do not interact. A job with no existing Rust deliverable reads no blob. Each call site carries
    /// its enclosing function: a site shown as `path:line` alone hid the mode path that reaches the
    /// function (the planner saw call sites without the function containing them), and the planner stopped
    /// at the first path it found. A second root cause: the brief showed only first-level callers, capped
    /// at 4 sites, so adjacent mode paths (`[parallel] max_concurrency` into `drain_concurrent` into
    /// landing) were hidden. Each shown site now lists the callers of its enclosing function, and one site
    /// stands for each distinct enclosing function. A name search can have false hits (a same-named
    /// function elsewhere). This is information in the brief, not a refusal.
    pub(super) fn deliverable_facts(
        &self,
        treeish: &str,
        paths: &[String],
    ) -> Result<Vec<DeliverableFact>> {
        let mut facts = Vec::new();
        for path in paths {
            let bytes = self.git.show_file(treeish, path)?.map(|b| b.len() as u64);
            facts.push(DeliverableFact {
                path: path.clone(),
                exists: bytes.is_some(),
                bytes,
                callers: None,
            });
        }
        let rust: BTreeSet<String> = facts
            .iter()
            .filter(|f| f.exists && f.path.ends_with(".rs"))
            .map(|f| f.path.clone())
            .collect();
        if rust.is_empty() {
            return Ok(facts);
        }
        let entries: Vec<_> = self
            .git
            .ls_tree(treeish)?
            .into_iter()
            .filter(|e| e.kind == "blob" && e.mode != "120000" && e.path.ends_with(".rs"))
            .collect();
        // The deliverables first: their function names say which calls to keep from every other file.
        let mut own: BTreeMap<String, SourceScan> = BTreeMap::new();
        let (mine, others): (Vec<_>, Vec<_>) = entries.iter().partition(|e| rust.contains(&e.path));
        for chunk in mine.chunks(BLOB_CHUNK) {
            let oids: Vec<String> = chunk.iter().map(|e| e.oid.clone()).collect();
            for (entry, blob) in chunk.iter().zip(self.git.cat_blobs(&oids)?) {
                if let Some(scan) = scan_source(&String::from_utf8_lossy(&blob)) {
                    own.insert(entry.path.clone(), scan);
                }
            }
        }
        let wanted: BTreeSet<&str> = own
            .values()
            .flat_map(|s| s.functions.iter().map(|(n, _)| n.as_str()))
            .collect();
        // name -> call sites (path, line, in test code, enclosing function) over every Rust file, the
        // deliverables included.
        let mut index: BTreeMap<String, Vec<Site>> = BTreeMap::new();
        // The same for every call, so the callers of an enclosing function can be found by its name.
        let mut all_calls: BTreeMap<String, Vec<Site>> = BTreeMap::new();
        let mut keep = |path: &str, scan: &SourceScan| {
            for call in &scan.calls {
                all_calls.entry(call.name.clone()).or_default().push(Site {
                    path: path.to_string(),
                    line: call.line,
                    test: call.test,
                    in_function: call.in_function.clone(),
                });
                if wanted.contains(call.name.as_str()) {
                    index.entry(call.name.clone()).or_default().push(Site {
                        path: path.to_string(),
                        line: call.line,
                        test: call.test,
                        in_function: call.in_function.clone(),
                    });
                }
            }
        };
        for (path, scan) in &own {
            keep(path, scan);
        }
        let mut not_searched: Vec<String> = Vec::new();
        for chunk in others.chunks(BLOB_CHUNK) {
            let oids: Vec<String> = chunk.iter().map(|e| e.oid.clone()).collect();
            for (entry, blob) in chunk.iter().zip(self.git.cat_blobs(&oids)?) {
                match scan_source(&String::from_utf8_lossy(&blob)) {
                    Some(scan) => keep(&entry.path, &scan),
                    None => not_searched.push(entry.path.clone()),
                }
            }
        }
        for fact in &mut facts {
            if !rust.contains(&fact.path) {
                continue;
            }
            let Some(scan) = own.get(&fact.path) else {
                fact.callers = Some(CallerList {
                    deliverable_parsed: false,
                    functions: Vec::new(),
                    unparsed: not_searched.clone(),
                });
                continue;
            };
            let mut functions = callers_of(&fact.path, scan, &index);
            add_reached_from(&mut functions, &all_calls);
            fact.callers = Some(CallerList {
                deliverable_parsed: true,
                functions,
                unparsed: not_searched.clone(),
            });
        }
        Ok(facts)
    }
}

/// Fills `reached_from` of each shown production site: the callers of its enclosing function, found by
/// name in `all_calls` (every call in every scanned Rust file). At most [`REACHED_FROM_SHOWN`] callers, one
/// per distinct (file, function), production before test; the rest are counted. A name search can have
/// false hits, as for the first level. Information only: nothing refuses a plan for omitting a caller.
fn add_reached_from(functions: &mut [FunctionCallers], all_calls: &BTreeMap<String, Vec<Site>>) {
    for site in functions.iter_mut().flat_map(|f| f.sites.iter_mut()) {
        let Some(wrapper) = site.in_function.clone() else {
            continue;
        };
        if site.test {
            continue;
        }
        let mut callers: Vec<CallSite> = all_calls
            .get(&wrapper)
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .filter(|s| s.in_function.as_deref() != Some(wrapper.as_str()))
            .map(|s| CallSite {
                path: s.path.clone(),
                line: s.line,
                test: s.test || !crate::code_health::is_measured(&s.path),
                in_function: s.in_function.clone(),
                reached_from: Vec::new(),
                reached_from_more: 0,
            })
            .collect();
        callers.sort_by(|a, b| (a.test, &a.path, a.line).cmp(&(b.test, &b.path, b.line)));
        let mut distinct = BTreeSet::new();
        callers.retain(|s| match &s.in_function {
            Some(f) => distinct.insert((s.path.clone(), f.clone())),
            None => true,
        });
        site.reached_from_more = callers.len().saturating_sub(REACHED_FROM_SHOWN);
        callers.truncate(REACHED_FROM_SHOWN);
        site.reached_from = callers;
    }
}

/// The functions `scan` declares in `path`, merged by name under the first declaration, with the call sites
/// found in `index`: other files first (production before test, at most [`CALL_SITES_SHOWN`] shown), and a
/// count of the sites in the file itself. Most-called-elsewhere functions come first. Each shown site keeps
/// its enclosing function (the root cause of the skipped mode paths: the planner saw call sites without
/// the function that contains them).
fn callers_of(
    path: &str,
    scan: &SourceScan,
    index: &BTreeMap<String, Vec<Site>>,
) -> Vec<FunctionCallers> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for (name, line) in &scan.functions {
        if !seen.insert(name.as_str()) {
            continue;
        }
        let all = index.get(name).map(Vec::as_slice).unwrap_or_default();
        let same_file = all.iter().filter(|s| s.path == path).count();
        let mut elsewhere: Vec<CallSite> = all
            .iter()
            .filter(|s| s.path != path)
            .map(|s| CallSite {
                path: s.path.clone(),
                line: s.line,
                test: s.test || !crate::code_health::is_measured(&s.path),
                in_function: s.in_function.clone(),
                reached_from: Vec::new(),
                reached_from_more: 0,
            })
            .collect();
        elsewhere.sort_by(|a, b| (a.test, &a.path, a.line).cmp(&(b.test, &b.path, b.line)));
        let total = elsewhere.len();
        // One site per distinct (file, enclosing function): several calls in one wrapper must not take
        // the slots that would show other wrappers. A call outside any function is kept as it is.
        let mut functions_seen = BTreeSet::new();
        elsewhere.retain(|s| match &s.in_function {
            Some(f) => functions_seen.insert((s.path.clone(), f.clone())),
            None => true,
        });
        elsewhere.truncate(CALL_SITES_SHOWN);
        out.push(FunctionCallers {
            function: name.clone(),
            line: *line,
            elsewhere: total,
            same_file,
            sites: elsewhere,
        });
    }
    out.sort_by(|a, b| (b.elsewhere, b.same_file, a.line).cmp(&(a.elsewhere, a.same_file, b.line)));
    out
}

impl Athena {
    /// Ends the job in planning: it fails before any code was written. Its verification result is unknown,
    /// not false: no verification could have failed (review F11).
    pub(super) fn stop_planning(&self, ctx: &RunContext<'_>, closing: &mut Closing, reason: &str) {
        closing.happened = self.failure(
            ctx,
            &format!("{} {reason}", athena_data::records::PLANNING_STOPPED_PREFIX),
        );
        closing.happened.verification_passed = None;
    }

    /// Job planning: up to `max_rounds` rounds of planner, Athena's own checks and critic, in a read-only
    /// snapshot of the prediction commit. Only critic reviews count toward `max_rounds`: a round is the
    /// critic's look at one plan. When Athena's own plan rules find a blocker or major problem in a plan,
    /// the plan goes straight back to the planner, with no critic call and without using the round, up to
    /// [`MAX_MECHANICAL_PASSES`] times per round; a plan that still breaks a rule after that stops the job.
    /// Round 1's first call runs at the ordinary planner model and effort; every later call, after a critic
    /// revise or a mechanical revision, runs at `[models] planner_revision_*` where set and not weaker
    /// (see `Models::planner_revision_setting`). A call whose effort that setting raised also gets its time
    /// limit multiplied by [`PLANNER_ESCALATED_TIMEOUT_FACTOR`]; any other call keeps `planner_timeout_s`.
    /// A critic's revise sends the planner a revision brief that quotes the previous plan and every
    /// finding. On accept, the invocations, plans and critiques go into `closing` and the rendered
    /// producer section is returned in [`Planned::Accepted`]. Reject, revise in the last round, or a
    /// failure of either agent stops the job: it is failed in `closing` and [`Planned::Stopped`] is returned.
    /// A reading the critic judged a misread does not stop the job here: the plan and critique are filed in
    /// `closing` and [`Planned::Misread`] carries the stop text, so that `dispatch` closes the job and the run
    /// reads the request again once (`Athena::read_again_after_misread`).
    pub(super) fn plan_round(
        &self,
        ctx: &RunContext<'_>,
        accepted: &AcceptedReading,
        checks: &[CheckView],
        closing: &mut Closing,
        seed: Option<PlanRevision>,
    ) -> Result<Planned> {
        let cfg = ctx
            .jc
            .config
            .job_plan
            .expect("planning runs only with [job_plan]");
        let resumed_from = seed.as_ref().and_then(|s| s.resumed_from.clone());
        let mut revision: Option<PlanRevision> = seed;
        for round in 1..=cfg.max_rounds {
            let mut mechanical_passes = 0;
            loop {
                let attempt = Attempt {
                    round,
                    mechanical_passes,
                    // A kept plan from an earlier job is revised in the first round only.
                    resumed_from: if round == 1 {
                        resumed_from.clone()
                    } else {
                        None
                    },
                };
                match self.planning_round(
                    ctx,
                    accepted,
                    checks,
                    closing,
                    attempt,
                    revision.take(),
                )? {
                    RoundEnd::Accepted(section) => return Ok(Planned::Accepted(section)),
                    RoundEnd::Stopped => return Ok(Planned::Stopped),
                    RoundEnd::Misread { stop_text } => return Ok(Planned::Misread { stop_text }),
                    RoundEnd::Revise(next) => {
                        revision = Some(*next);
                        break;
                    }
                    RoundEnd::Mechanical(next) => {
                        mechanical_passes += 1;
                        revision = Some(*next);
                    }
                }
            }
        }
        unreachable!("the last round either accepts or stops the job")
    }

    /// One planner call in a planning round, then Athena's own checks, then (if they pass) the critic; see
    /// [`Self::plan_round`].
    fn planning_round(
        &self,
        ctx: &RunContext<'_>,
        accepted: &AcceptedReading,
        checks: &[CheckView],
        closing: &mut Closing,
        attempt: Attempt,
        revision: Option<PlanRevision>,
    ) -> Result<RoundEnd> {
        let Attempt {
            round,
            mechanical_passes,
            resumed_from,
        } = attempt;
        let jc = ctx.jc;
        let cfg = jc
            .config
            .job_plan
            .expect("planning runs only with [job_plan]");
        let id = ctx.id().clone();
        let p = ctx.prediction.clone();
        let request = ctx
            .job
            .request
            .as_ref()
            .map(|r| r.text.clone())
            .unwrap_or_default();
        let grant = planning_grant();
        let snap_dir = self.state.job_dir(&id).join(format!("plan-{round}"));
        let no_env = std::collections::BTreeMap::new();
        let verifier_commands = ctx.capability.verifier_grant(jc).commands;

        // The planner.
        if let Err(e) = self.preflight(jc, ctx.spent(closing), ReserveStage::Planner { round }) {
            self.stop_planning(ctx, closing, &format!("{e}"));
            return Ok(RoundEnd::Stopped);
        }
        let paths: Vec<String> = accepted.deliverables.iter().map(|d| d.0.clone()).collect();
        let facts = self.deliverable_facts(&p, &paths)?;
        // A revision call (after a critic revise or a mechanical plan-rule revision) may run at the
        // `[models] planner_revision_*` setting; round 1 and a seeded first call keep the ordinary one. When
        // the revision raises the effort, the time limit grows by PLANNER_ESCALATED_TIMEOUT_FACTOR.
        let base_effort = jc.config.effort_for(Role::Planner).to_string();
        let mut model = ctx.reading.producer_model.clone();
        let mut effort = base_effort.clone();
        let mut timeout_s = cfg.planner_timeout_s;
        if round > 1 || mechanical_passes > 0 {
            (model, effort) = jc.config.models.planner_revision_setting(&model, &effort);
            // `planner_revision_setting` keeps the current effort for an unset, equal or weaker key, so a
            // different string means the effort was raised.
            if effort != base_effort {
                timeout_s = cfg
                    .planner_timeout_s
                    .saturating_mul(PLANNER_ESCALATED_TIMEOUT_FACTOR);
            }
        }
        // The brief names the snapshot through the same function that gives it to the policy file, so the
        // brief never names a directory the policy refuses.
        let evidence = self
            .evidence_for(&id, Role::Planner)
            .map(|dir| dir.display().to_string());
        let planner_brief_text = planner_brief_with_evidence(
            &PlannerInputs {
                job: id.as_str().to_string(),
                request: request.clone(),
                reading: accepted.clone(),
                checks: checks.to_vec(),
                verifier_commands: athena_agent::policy::describe_commands(&verifier_commands),
                deliverable_facts: facts,
                revision,
            },
            evidence.as_deref(),
        );
        let composed = compose(&[CONTRACT.into(), PLANNER_FRAME.into()]);
        crate::pin::remove_tree(&snap_dir)?;
        Snapshot::create(&self.git, &p, &p, &snap_dir, SnapshotRepo::PlainWithHistory)?;
        let seq = ctx.next_seq(closing);
        let mut spec = self.agent_spec(
            jc,
            &id,
            seq,
            Role::Planner,
            &model,
            &composed,
            planner_brief_text,
            &grant,
            &snap_dir,
            Side::Read,
            &no_env,
            cfg.planner_usd,
            timeout_s,
            plan_schema(),
        )?;
        spec.effort = effort.clone();
        let invoked = self.invoke_and_record(
            &InvocationFacts {
                job: &id,
                spec: &spec,
                composed: &composed,
                config: &jc.config,
                fake: self.is_fake(),
            },
            ctx.redactor,
        )?;
        let _ = crate::pin::remove_tree(&snap_dir);
        let (output, record) = match invoked {
            Ok(done) => done,
            Err(error) => {
                self.stop_planning(ctx, closing, &format!("the planner could not run: {error}"));
                return Ok(RoundEnd::Stopped);
            }
        };
        ctx.ui.line(&format!(
            "planner    {model} · {effort} · {:.0}s · {}",
            output.wall_s,
            cost_text(&record)
        ));
        closing.new_invocations.push(record.clone());
        if output.outcome != InvocationOutcome::Success {
            let why = record.detail.clone().unwrap_or_default();
            self.stop_planning(
                ctx,
                closing,
                &format!("the planner did not complete: {why}"),
            );
            return Ok(RoundEnd::Stopped);
        }
        let plan_output = match output
            .structured
            .clone()
            .map(serde_json::from_value::<PlanOutput>)
        {
            Some(Ok(raw)) => redacted(raw, ctx.redactor)?,
            _ => {
                self.stop_planning(ctx, closing, "the planner returned no valid plan");
                return Ok(RoundEnd::Stopped);
            }
        };
        let mut plan = plan_record(&id, round, seq, plan_output, &|path| {
            Ok(self.git.show_file(&p, path)?.is_some())
        })?;
        plan.resumed_from = resumed_from;
        let section = render_plan_section(&plan);
        plan.producer_section_sha256 = sha256_hex(section.as_bytes());
        if let Err(e) = plan.validate() {
            self.stop_planning(ctx, closing, &format!("the plan is invalid: {e}"));
            return Ok(RoundEnd::Stopped);
        }

        // Athena's own checks, at no model cost. A major finding sends the plan back to the planner without a
        // critic call and without using the round, up to MAX_MECHANICAL_PASSES times in a round. The checks
        // include the open-questions rule: only a `User:` or `Host:` question stays open, so a question that
        // reading the code settles never costs a critic round. They also refuse a risk or a dependent that
        // defers the search for callers and tests to the producer, and an open question about whether
        // existing tests break or what a named function does on its failure or retry path, so impact the
        // planner can find by searching is never left open.
        let athena_findings = plan_findings(
            &plan,
            ctx.reading,
            &Policy {
                role: Role::Verifier,
                root: self.state.job_dir(&id),
                commands: verifier_commands,
                writes: false,
                evidence: None,
            },
            &|path| self.git.path_is_tree(&p, path).unwrap_or(false),
        );
        if athena_findings
            .iter()
            .any(|f| matches!(f.severity, Severity::Blocker | Severity::Major))
        {
            if mechanical_passes < MAX_MECHANICAL_PASSES {
                ctx.ui.line(&format!(
                    "athena     plan round {round}: {} finding(s); no critic call; revising (pass {} of {MAX_MECHANICAL_PASSES})",
                    athena_findings.len(),
                    mechanical_passes + 1
                ));
                return Ok(RoundEnd::Mechanical(Box::new(PlanRevision {
                    previous: plan,
                    findings: athena_findings,
                    resumed_from: None,
                })));
            }
            self.stop_on_mechanical_limit(ctx, closing, plan, athena_findings);
            return Ok(RoundEnd::Stopped);
        }

        self.critic_round(ctx, accepted, closing, plan, athena_findings, section)
    }

    /// Stops the job when a plan still breaks Athena's own plan rules after the last mechanical revision.
    fn stop_on_mechanical_limit(
        &self,
        ctx: &RunContext<'_>,
        closing: &mut Closing,
        plan: JobPlan,
        findings: Vec<Finding>,
    ) {
        let round = plan.round;
        let max_rounds = ctx
            .jc
            .config
            .job_plan
            .expect("planning runs only with [job_plan]")
            .max_rounds;
        ctx.ui.line(&format!(
            "athena     plan round {round}: {} finding(s); no critic call; stopping",
            findings.len()
        ));
        let reason = format!(
            "the plan still broke Athena's own plan rules after {MAX_MECHANICAL_PASSES} mechanical revisions (round {round} of {max_rounds}). Findings: {}",
            findings_line(&findings)
        );
        let critique = Critique {
            job: ctx.id().clone(),
            round,
            at: crate::now(),
            invocation_seq: None,
            agent_verdict: None,
            final_verdict: CritiqueVerdict::Revise,
            findings,
            request_reading_mismatch: None,
            summary: Some(
                "Athena's own checks found a major problem in the plan; the critic was not called."
                    .into(),
            ),
        };
        // The plan and its Athena-only critique stand as the round's records, as evidence of the stop.
        closing.plans.push(plan);
        closing.critiques.push(critique);
        self.stop_planning(ctx, closing, &reason);
    }

    /// The critic half of a planning round, run after Athena's own checks pass; see [`Self::plan_round`].
    fn critic_round(
        &self,
        ctx: &RunContext<'_>,
        accepted: &AcceptedReading,
        closing: &mut Closing,
        plan: JobPlan,
        athena_findings: Vec<Finding>,
        section: String,
    ) -> Result<RoundEnd> {
        let round = plan.round;
        let jc = ctx.jc;
        let cfg = jc
            .config
            .job_plan
            .expect("planning runs only with [job_plan]");
        let last_round = round >= cfg.max_rounds;
        let id = ctx.id().clone();
        let p = ctx.prediction.clone();
        let request = ctx
            .job
            .request
            .as_ref()
            .map(|r| r.text.clone())
            .unwrap_or_default();
        let grant = planning_grant();
        let snap_dir = self.state.job_dir(&id).join(format!("plan-{round}"));
        let no_env = std::collections::BTreeMap::new();

        // The critic.
        if let Err(e) = self.preflight(jc, ctx.spent(closing), ReserveStage::Critic { round }) {
            self.stop_planning(ctx, closing, &format!("{e}"));
            // The plan stands as a record even though no critic reviewed it.
            closing.plans.push(plan);
            return Ok(RoundEnd::Stopped);
        }
        let evidence = self
            .evidence_for(&id, Role::Critic)
            .map(|dir| dir.display().to_string());
        let critic_brief_text = critic_brief_with_evidence(
            &CriticInputs {
                job: id.as_str().to_string(),
                request,
                reading: accepted.clone(),
                plan: plan.clone(),
                athena_findings: athena_findings.clone(),
                earlier_rounds: earlier_rounds(&closing.plans, &closing.critiques, round),
            },
            evidence.as_deref(),
        );
        let composed = compose(&[CONTRACT.into(), CRITIC_FRAME.into()]);
        Snapshot::create(&self.git, &p, &p, &snap_dir, SnapshotRepo::PlainWithHistory)?;
        let model = ctx.reading.verifier_model.clone();
        let critic_seq = ctx.next_seq(closing);
        let spec = self.agent_spec(
            jc,
            &id,
            critic_seq,
            Role::Critic,
            &model,
            &composed,
            critic_brief_text,
            &grant,
            &snap_dir,
            Side::Read,
            &no_env,
            cfg.critic_usd,
            cfg.critic_timeout_s,
            critic_schema(),
        )?;
        let invoked = self.invoke_and_record(
            &InvocationFacts {
                job: &id,
                spec: &spec,
                composed: &composed,
                config: &jc.config,
                fake: self.is_fake(),
            },
            ctx.redactor,
        )?;
        let _ = crate::pin::remove_tree(&snap_dir);
        let (output, record) = match invoked {
            Ok(done) => done,
            Err(error) => {
                self.stop_planning(ctx, closing, &format!("the critic could not run: {error}"));
                return Ok(RoundEnd::Stopped);
            }
        };
        ctx.ui.line(&format!(
            "critic     {model} · {:.0}s · {}",
            output.wall_s,
            cost_text(&record)
        ));
        closing.new_invocations.push(record.clone());
        if output.outcome != InvocationOutcome::Success {
            let why = record.detail.clone().unwrap_or_default();
            self.stop_planning(ctx, closing, &format!("the critic did not complete: {why}"));
            return Ok(RoundEnd::Stopped);
        }
        let critic_output = match output
            .structured
            .clone()
            .map(serde_json::from_value::<CriticOutput>)
        {
            Some(Ok(raw)) => redacted(raw, ctx.redactor)?,
            _ => {
                self.stop_planning(ctx, closing, "the critic returned no valid critique");
                return Ok(RoundEnd::Stopped);
            }
        };
        let agent_verdict = match critic_output.verdict {
            CritiqueVerdictOutput::Accept => CritiqueVerdict::Accept,
            CritiqueVerdictOutput::Revise => CritiqueVerdict::Revise,
            CritiqueVerdictOutput::Reject => CritiqueVerdict::Reject,
        };
        let findings = critic_findings(athena_findings, &critic_output);
        let verdict = plan_verdict(agent_verdict, &findings);
        let critique = Critique {
            job: id.clone(),
            round,
            at: crate::now(),
            invocation_seq: Some(critic_seq),
            agent_verdict: Some(agent_verdict),
            final_verdict: verdict,
            findings,
            // Stored only for a real misread: the boolean decides, and the text only explains it.
            request_reading_mismatch: critic_output.request_misread.then(|| {
                athena_context::outputs::misread_explanation(
                    critic_output.request_misread_reason.as_deref(),
                )
            }),
            summary: Some(critic_output.summary.clone()),
        };
        if let Err(e) = critique.validate() {
            self.stop_planning(ctx, closing, &format!("the critique is invalid: {e}"));
            return Ok(RoundEnd::Stopped);
        }
        self.end_round(
            ctx,
            closing,
            plan,
            critique,
            critic_output.request_misread,
            section,
            last_round,
            cfg.max_rounds,
        )
    }

    /// Files a round's plan and critique and decides what follows. Athena decides the verdict as
    /// `verify::judge` does: the plan is accepted only when the critic accepts and neither source holds a
    /// blocker or major finding. Reject or revise in the last round stops the job. A misread reading does
    /// not stop it here: the round returns [`RoundEnd::Misread`] with the stop text, and the caller decides
    /// whether the job is closed with that text (it is, by `dispatch`) and whether the request is read again.
    #[allow(clippy::too_many_arguments)]
    fn end_round(
        &self,
        ctx: &RunContext<'_>,
        closing: &mut Closing,
        plan: JobPlan,
        critique: Critique,
        request_misread: bool,
        section: String,
        last_round: bool,
        max_rounds: u32,
    ) -> Result<RoundEnd> {
        let round = plan.round;
        let verdict = critique.final_verdict;
        // The stored text is only the explanation for the stop message; `request_misread` decides.
        let how = critique
            .request_reading_mismatch
            .clone()
            .unwrap_or_default();
        let findings = critique.findings.clone();
        let summary = critique.summary.clone().unwrap_or_default();
        closing.plans.push(plan.clone());
        closing.critiques.push(critique);
        let text = |why: &str| -> String {
            format!(
                "{why} (round {round} of {max_rounds}). {summary} Findings: {}",
                findings_line(&findings)
            )
        };
        if request_misread {
            return Ok(RoundEnd::Misread {
                stop_text: text(&format!(
                    "the critic judged that the reading misread the request: {how}"
                )),
            });
        }
        let mut stop = |why: String| -> Result<RoundEnd> {
            self.stop_planning(ctx, closing, &text(&why));
            Ok(RoundEnd::Stopped)
        };
        match verdict {
            CritiqueVerdict::Accept => Ok(RoundEnd::Accepted(section)),
            CritiqueVerdict::Reject => stop("the critic rejected the plan".into()),
            CritiqueVerdict::Revise if last_round => {
                stop(athena_data::records::PLANNING_CAP_REASON.into())
            }
            CritiqueVerdict::Revise => Ok(RoundEnd::Revise(Box::new(PlanRevision {
                previous: plan,
                findings: findings.clone(),
                resumed_from: None,
            }))),
        }
    }
}

/// The critic's history for a round: every earlier critic round of this job, oldest first, as the plan the
/// critic reviewed and the findings on it (the critic's and Athena's, as stored in the critique). `plans` and
/// `critiques` are the job's own lists, which `end_round` fills in step; a critique with no plan of the same
/// round is skipped. The planner's answer to a round is the next plan, so no answer is stored. Nothing here is
/// saved: the history is built from records the job already holds.
fn earlier_rounds(
    plans: &[JobPlan],
    critiques: &[Critique],
    before_round: u32,
) -> Vec<EarlierRound> {
    let mut rounds: Vec<EarlierRound> = critiques
        .iter()
        .filter(|c| c.round < before_round)
        .filter_map(|c| {
            plans
                .iter()
                .find(|p| p.round == c.round)
                .map(|p| EarlierRound {
                    plan: p.clone(),
                    findings: c.findings.clone(),
                })
        })
        .collect();
    rounds.sort_by_key(|r| r.plan.round);
    rounds
}

/// How many times in one planning round the planner may revise a plan that breaks Athena's own plan rules
/// before the critic sees it. These passes call no critic and do not count toward `max_rounds`. A plan that
/// still breaks a rule after this many passes stops the job in planning.
pub(super) const MAX_MECHANICAL_PASSES: u32 = 2;

/// The factor applied to `planner_timeout_s` for a planner call whose effort `[models] planner_revision_effort`
/// raised above the planner's own. A stronger effort takes longer: in job 20261114-041123-hvyh, round 2 ran at
/// xhigh for 606 s against a 600 s limit and was stopped. The factor 2 is an estimate from that one
/// observation, not a measured bound. A call at the ordinary effort keeps `planner_timeout_s` unchanged.
pub(super) const PLANNER_ESCALATED_TIMEOUT_FACTOR: u64 = 2;

/// Which planner call of which planning round is being made.
struct Attempt {
    /// The critic round this plan is for, counted from 1; only critic reviews advance it.
    round: u32,
    /// How many mechanical revisions this round has already used.
    mechanical_passes: u32,
    /// The earlier job whose kept plan the round revises (a retry's first round only).
    resumed_from: Option<JobId>,
}

/// How one planning round ended.
enum RoundEnd {
    /// The plan was accepted; the producer's section, rendered from it.
    Accepted(String),
    /// The critic's review asks for a revision: the planner is asked again in the next round, with the
    /// previous plan and every finding.
    Revise(Box<PlanRevision>),
    /// Athena's own plan rules found a blocker or major problem: the planner is asked again in the same
    /// round, with no critic call. Nothing is filed for this plan.
    Mechanical(Box<PlanRevision>),
    /// The job failed in planning; `closing` holds the failure.
    Stopped,
    /// The critic judged that the reading misread the request. The plan and critique are filed in `closing`,
    /// but the job is not yet failed: the caller closes it with `stop_text`.
    Misread { stop_text: String },
}

/// How job planning ended; see [`Athena::plan_round`].
pub(super) enum Planned {
    /// The accepted plan, as the producer's section.
    Accepted(String),
    /// The job failed in planning; `closing` holds the failure.
    Stopped,
    /// The critic judged that the reading misread the request; `stop_text` is the reason to close the job
    /// with. `closing` holds the plan and critique but no failure.
    Misread { stop_text: String },
}

/// Findings on one line each, joined by `; `, for a failure reason.
fn findings_line(findings: &[Finding]) -> String {
    if findings.is_empty() {
        return "(none recorded)".into();
    }
    findings
        .iter()
        .map(|f| {
            let location = f
                .location
                .as_deref()
                .map_or(String::new(), |l| format!(" ({l})"));
            format!(
                "{}: {}{location}",
                format!("{:?}", f.severity).to_lowercase(),
                f.summary.trim()
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// Redacts every string of an agent's structured output, by redacting its JSON text and reading it back.
fn redacted<T: serde::Serialize + serde::de::DeserializeOwned>(
    value: T,
    redactor: &Redactor,
) -> Result<T> {
    let mut text = vec![serde_json::to_string(&value)?];
    redactor.redact_all(&mut text)?;
    serde_json::from_str(&text[0]).context("the redacted output is no longer valid")
}

/// The `athena.job-plan/1` record of a planner's output. Athena sets whether each file is governance and
/// whether it exists. The caller sets `producer_section_sha256` once the section is rendered.
fn plan_record(
    job: &JobId,
    round: u32,
    invocation_seq: u32,
    out: PlanOutput,
    exists: &dyn Fn(&str) -> Result<bool>,
) -> Result<JobPlan> {
    let mut files = Vec::new();
    for f in out.files {
        files.push(PlanFile {
            governance: is_governance(&f.path),
            exists: exists(&f.path)?,
            action: match f.action {
                DeliverableActionOutput::Create => DeliverableAction::Create,
                DeliverableActionOutput::Modify => DeliverableAction::Modify,
                DeliverableActionOutput::Delete => DeliverableAction::Delete,
            },
            path: f.path,
            purpose: f.purpose,
        });
    }
    Ok(JobPlan {
        job: job.clone(),
        round,
        at: crate::now(),
        invocation_seq,
        approach: out.approach,
        decisions: out
            .decisions
            .into_iter()
            .map(|d| PlanDecision {
                choice: d.choice,
                reason: d.reason,
                rejected: d
                    .rejected
                    .into_iter()
                    .map(|r| RejectedOption {
                        option: r.option,
                        why: r.why,
                    })
                    .collect(),
            })
            .collect(),
        files,
        steps: out.steps,
        risks: out
            .risks
            .into_iter()
            .map(|r| PlanRisk {
                risk: r.risk,
                mitigation: r.mitigation,
            })
            .collect(),
        dependents: out
            .dependents
            .into_iter()
            .map(|d| PlanDependent {
                name: d.name,
                dependent: d.dependent,
                kind: match d.kind {
                    DependentKindOutput::Code => DependentKind::Code,
                    DependentKindOutput::Rule => DependentKind::Rule,
                    DependentKindOutput::HostSetting => DependentKind::HostSetting,
                },
                test: d.test,
                reason: d.reason,
            })
            .collect(),
        demonstrations: out
            .demonstrations
            .into_iter()
            .map(|d| Demonstration {
                criterion: d.criterion,
                method: d.method,
                command: d.command,
                observes: d.observes,
                fails_without: d.fails_without,
                seam: d.seam,
            })
            .collect(),
        open_questions: out.open_questions,
        producer_section_sha256: "0".repeat(64),
        resumed_from: None,
    })
}

/// What the planner and the critic may do: read, search and list files in their snapshot. No Bash, no git
/// command, no writes. The history they see is a generated file, not a repository.
fn planning_grant() -> crate::capability::ToolGrant {
    crate::capability::ToolGrant {
        tools: vec!["Read".into(), "Grep".into(), "Glob".into()],
        commands: std::collections::BTreeMap::new(),
        writes: false,
        permission_mode: "dontAsk".into(),
    }
}

#[cfg(test)]
mod planning_grant_tests {
    use super::*;

    #[test]
    fn the_planner_and_critic_grant_has_no_bash_no_git_and_no_writes() {
        let grant = planning_grant();
        assert_eq!(grant.tools, ["Read", "Grep", "Glob"]);
        assert!(!grant.tools.iter().any(|t| t == "Bash"));
        assert!(grant.commands.is_empty(), "no command, so no git command");
        assert!(!grant.writes);
        assert_eq!(grant.permission_mode, "dontAsk");
    }

    #[test]
    fn the_briefs_and_the_snapshot_agree_on_the_history_file() {
        assert_eq!(
            athena_context::briefs::HISTORY_FILE,
            athena_git::snapshot::HISTORY_FILE
        );
        assert_eq!(
            athena_context::briefs::HISTORY_LIMIT,
            athena_git::snapshot::HISTORY_LIMIT
        );
    }
}

#[cfg(test)]
mod caller_scan_tests {
    use super::*;

    fn names(scan: &SourceScan) -> Vec<&str> {
        scan.functions.iter().map(|(n, _)| n.as_str()).collect()
    }

    fn calls_of(scan: &SourceScan, name: &str) -> Vec<(u32, bool)> {
        scan.calls
            .iter()
            .filter(|c| c.name == name)
            .map(|c| (c.line, c.test))
            .collect()
    }

    fn enclosing_of(scan: &SourceScan, name: &str) -> Vec<Option<String>> {
        scan.calls
            .iter()
            .filter(|c| c.name == name)
            .map(|c| c.in_function.clone())
            .collect()
    }

    #[test]
    fn enclosing_function_nesting() {
        let text = "fn outer() {\n    let c = || target();\n    fn inner() {\n        target();\n    }\n    assert_eq!(target(), 1);\n}\n\
                    impl W {\n    fn flush(&self) {\n        target();\n    }\n}\nstatic X: u32 = target();\n";
        let scan = scan_source(text).unwrap();
        let some = |n: &str| Some(n.to_string());
        // Line order: closure in `outer`, nested fn `inner`, macro argument in `outer`, method `flush`,
        // module-level static.
        assert_eq!(
            enclosing_of(&scan, "target"),
            [
                some("outer"),
                some("inner"),
                some("outer"),
                some("flush"),
                None
            ]
        );
    }

    #[test]
    fn functions_and_calls_come_with_their_lines() {
        let text =
            "fn alpha() {\n    beta();\n    x.gamma(1);\n    Foo::delta();\n}\nfn beta() {}\n";
        let scan = scan_source(text).unwrap();
        assert_eq!(
            scan.functions,
            [("alpha".to_string(), 1), ("beta".to_string(), 6)]
        );
        assert_eq!(calls_of(&scan, "beta"), [(2, false)]);
        assert_eq!(calls_of(&scan, "gamma"), [(3, false)]);
        assert_eq!(calls_of(&scan, "delta"), [(4, false)]);
    }

    #[test]
    fn a_production_fn_after_a_mid_file_test_module_is_still_listed() {
        let text = "fn before() {}\n#[cfg(test)]\nmod seam {\n    fn seam_only() {}\n}\nfn after_the_seam() {\n    before();\n}\n\
                    #[test]\nfn a_test() {\n    before();\n}\n";
        let scan = scan_source(text).unwrap();
        assert_eq!(names(&scan), ["before", "after_the_seam"]);
        // One production call (line 7) and one test call (line 11).
        assert_eq!(calls_of(&scan, "before"), [(7, false), (11, true)]);
    }

    #[test]
    fn calls_in_macro_arguments_are_found_and_declarations_in_macros_are_not() {
        let text = "fn run() {\n    assert_eq!(land(1), 2);\n    let t = format!(\"{}\", cost(&r));\n}\n\
                    macro_rules! m { ($x:expr) => { skipped($x) }; }\nfn other() { helper!(fn inner() {}); }\n";
        let scan = scan_source(text).unwrap();
        assert_eq!(calls_of(&scan, "land"), [(2, false)]);
        assert_eq!(calls_of(&scan, "cost"), [(3, false)]);
        assert!(calls_of(&scan, "skipped").is_empty(), "macro_rules body");
        assert!(calls_of(&scan, "inner").is_empty(), "a fn declaration");
    }

    #[test]
    fn strings_comments_declarations_and_names_passed_by_value_are_not_calls() {
        let text = "fn target() {}\nfn user() {\n    let s = \"target(\";\n    // target(\n    let f = target;\n    run(target);\n}\n";
        let scan = scan_source(text).unwrap();
        assert!(calls_of(&scan, "target").is_empty(), "{:?}", scan.calls);
        assert_eq!(calls_of(&scan, "run"), [(6, false)]);
    }

    #[test]
    fn a_test_item_marks_the_calls_inside_it_and_duplicate_names_are_kept_for_the_merge() {
        let text = "struct S;\nimpl S {\n    fn new() {}\n}\nstruct T;\nimpl T {\n    fn new() {}\n}\n\
                    #[cfg(test)]\nimpl S {\n    fn helper() { new(); }\n}\n";
        let scan = scan_source(text).unwrap();
        assert_eq!(names(&scan), ["new", "new"]);
        assert_eq!(calls_of(&scan, "new"), [(11, true)]);
    }

    #[test]
    fn text_that_does_not_parse_gives_none() {
        assert!(scan_source("fn broken( {").is_none());
    }

    #[test]
    fn duplicate_names_merge_under_the_first_declaration_and_sites_are_capped_and_ordered() {
        let scan = scan_source("fn new() {}\nfn new() {}\nfn zero() {}\n").unwrap();
        let mut index: BTreeMap<String, Vec<Site>> = BTreeMap::new();
        let site = |path: &str, line: u32, test: bool| Site {
            path: path.to_string(),
            line,
            test,
            in_function: None,
        };
        let sites = vec![
            site("tests/it.rs", 1, true),
            site("src/b.rs", 9, false),
            site("src/a.rs", 5, false),
            site("src/a.rs", 2, false),
            site("src/c.rs", 3, false),
            site("src/self.rs", 8, false),
            site("src/d.rs", 4, true),
        ];
        index.insert("new".into(), sites);
        let list = callers_of("src/self.rs", &scan, &index);
        assert_eq!(list.len(), 2, "the two `new` merge");
        let new = &list[0];
        assert_eq!((new.function.as_str(), new.line), ("new", 1));
        assert_eq!((new.elsewhere, new.same_file), (6, 1));
        let shown: Vec<(&str, u32, bool)> = new
            .sites
            .iter()
            .map(|s| (s.path.as_str(), s.line, s.test))
            .collect();
        assert_eq!(
            shown,
            [
                ("src/a.rs", 2, false),
                ("src/a.rs", 5, false),
                ("src/b.rs", 9, false),
                ("src/c.rs", 3, false)
            ]
        );
        assert_eq!(list[1].function, "zero");
        assert_eq!((list[1].elsewhere, list[1].same_file), (0, 0));
    }
}
