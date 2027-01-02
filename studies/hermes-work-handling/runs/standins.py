"""Small stand-ins for the packages that Hermes needs and this machine lacks.

Hermes's own code runs unchanged. Only what it imports from elsewhere is replaced: the `openai` client, whose answers
come from a script, `httpx`, the YAML reader and a few packages that are imported and never used here.
"""

import importlib.abc
import importlib.machinery
import sys
import threading
import types

import yaml

# What the next model call does: a function from the request to a reply (`text`, `calls`) or an exception to raise.
script = None
requests = []
_lock = threading.Lock()


def _module(name, **names):
    module = types.ModuleType(name)
    module.__path__ = []
    module.__spec__ = importlib.machinery.ModuleSpec(name, None, is_package=True)
    module.__dict__.update(names)
    sys.modules[name] = module
    parent, _, last = name.rpartition(".")
    if parent in sys.modules:
        setattr(sys.modules[parent], last, module)
    return module


class Loose(types.SimpleNamespace):
    """A reply object: a field that is not there reads as absent, and `model_dump` gives plain data."""

    def model_dump(self, **_):
        plain = lambda v: v.model_dump() if isinstance(v, Loose) else [plain(x) for x in v] if isinstance(v, list) else v
        return {k: plain(v) for k, v in vars(self).items()}


def _yaml():
    class YAML:
        def __init__(self, typ="safe", pure=False):
            self.typ = typ

        def load(self, document):
            return yaml.load(document, Loader=yaml.BaseLoader if self.typ == "base" else yaml.SafeLoader)

        def dump(self, data, stream):
            stream.write(yaml.safe_dump(data))

    blank = type("Blank", (), {})
    _module("ruamel")
    _module("ruamel.yaml", YAML=YAML)
    _module("ruamel.yaml.emitter", RoundTripEmitter=blank)
    _module("ruamel.yaml.error", YAMLError=yaml.YAMLError)
    _module("ruamel.yaml.events", MappingEndEvent=blank)
    _module("ruamel.yaml.resolver", VersionedResolver=blank)


def _httpx():
    class HTTPError(Exception):
        pass

    names = {"HTTPError": HTTPError, "InvalidURL": type("InvalidURL", (Exception,), {})}
    parents = {
        "RequestError": "HTTPError", "TransportError": "RequestError", "TimeoutException": "TransportError",
        "NetworkError": "TransportError", "ConnectTimeout": "TimeoutException", "ReadTimeout": "TimeoutException",
        "WriteTimeout": "TimeoutException", "PoolTimeout": "TimeoutException", "ConnectError": "NetworkError",
        "ReadError": "NetworkError", "WriteError": "NetworkError", "CloseError": "NetworkError",
        "ProtocolError": "TransportError", "RemoteProtocolError": "ProtocolError",
        "LocalProtocolError": "ProtocolError", "ProxyError": "TransportError", "UnsupportedProtocol": "TransportError",
        "DecodingError": "RequestError", "TooManyRedirects": "RequestError", "HTTPStatusError": "HTTPError",
        "StreamError": "HTTPError",
    }
    for name, parent in parents.items():
        names[name] = type(name, (names[parent],), {})

    class Blank:
        def __init__(self, *args, **kwargs):
            self.is_closed = False
            self.headers, self.event_hooks = kwargs.get("headers") or {}, {"request": [], "response": []}

        def close(self):
            self.is_closed = True

        def _refuse(self, *args, **kwargs):
            raise names["ConnectError"]("the stand-in for httpx opens no connection")

        get = post = request = stream = send = _refuse

    for name in ("Client", "AsyncClient", "Response", "Timeout", "Request", "URL", "HTTPTransport", "AsyncHTTPTransport",
                 "Limits", "Headers", "ByteStream", "SyncByteStream", "AsyncByteStream", "BaseTransport",
                 "AsyncBaseTransport", "Auth", "Proxy"):
        names[name] = type(name, (Blank,), {})
    names.update(get=Blank()._refuse, post=Blank()._refuse, request=Blank()._refuse, __version__="0")
    _module("httpx", **names)


class _Completions:
    def create(self, **request):
        with _lock:
            requests.append(request)
        reply = script(request)
        if isinstance(reply, BaseException):
            raise reply
        calls = [
            Loose(id=call.get("id") or f"call_{len(requests)}_{i}", type="function", index=i,
                  function=Loose(name=call["name"], arguments=call["arguments"]))
            for i, call in enumerate(reply.get("calls") or [])
        ]
        finish = reply.get("finish") or ("tool_calls" if calls else "stop")
        written = reply.get("tokens", 10)
        read = reply.get("prompt_tokens", 100)
        usage = None if written is None else Loose(prompt_tokens=read, completion_tokens=written, total_tokens=read + written)
        text = reply.get("text")
        if not request.get("stream"):
            message = Loose(role="assistant", content=text, tool_calls=calls or None, refusal=None)
            return Loose(id="r", model=request["model"], usage=usage, error=None,
                         choices=[Loose(index=0, message=message, finish_reason=finish)])
        delta = Loose(role="assistant", content=text, tool_calls=calls or None)
        end = Loose(role=None, content=None, tool_calls=None)
        return _Stream([
            Loose(id="r", model=request["model"], usage=None, choices=[Loose(index=0, delta=delta, finish_reason=None)]),
            Loose(id="r", model=request["model"], usage=usage, choices=[Loose(index=0, delta=end, finish_reason=finish)]),
        ])


class _Stream(list):
    response = None

    def close(self):
        pass


def _openai():
    class OpenAI:
        def __init__(self, **kwargs):
            self.api_key, self.base_url = kwargs.get("api_key"), kwargs.get("base_url")
            self.chat = Loose(completions=_Completions())
            self._client = kwargs.get("http_client")

        def close(self):
            pass

        def with_options(self, **_):
            return self

        def is_closed(self):
            return False

    class APIError(Exception):
        def __init__(self, message, *, status=None, body=None, headers=None):
            super().__init__(message)
            self.message, self.body, self.code = message, body, None
            if status is not None:
                self.status_code = status
                self.response = Loose(status_code=status, headers=headers or {}, text=str(body or ""), request=None)

    names = {"OpenAI": OpenAI, "AsyncOpenAI": OpenAI, "APIError": APIError, "OpenAIError": APIError, "__version__": "0"}
    for name in ("APIStatusError", "APIConnectionError"):
        names[name] = type(name, (APIError,), {})
    names["APITimeoutError"] = type("APITimeoutError", (names["APIConnectionError"],), {})
    for name in ("RateLimitError", "BadRequestError", "AuthenticationError", "InternalServerError", "NotFoundError",
                 "PermissionDeniedError"):
        names[name] = type(name, (names["APIStatusError"],), {})
    _module("openai", **names)
    for name in ("resources", "resources.chat", "resources.responses", "types"):
        _module(f"openai.{name}")
    _module("openai._base_client", platform_headers=lambda *_, **__: {}, AsyncHttpxClientWrapper=OpenAI)


class _Unused(importlib.abc.MetaPathFinder, importlib.abc.Loader):
    """Packages that are imported on the way and whose work no scene needs."""

    names = {"jinja2", "fire", "croniter", "prompt_toolkit", "aiohttp", "psutil", "snowballstemmer", "anyio", "httpcore",
             "markdown", "tomli_w", "defusedxml", "firecrawl_anydoc"}

    def find_spec(self, name, path, target=None):
        if name.split(".")[0] in self.names:
            return importlib.machinery.ModuleSpec(name, self, is_package=True)
        return None

    def create_module(self, spec):
        module = types.ModuleType(spec.name)
        module.__getattr__ = lambda attribute: _missing(spec.name, attribute)
        return module

    def exec_module(self, module):
        pass


def _missing(module, attribute):
    if attribute.startswith("__"):
        raise AttributeError(attribute)
    return type(attribute, (Exception,), {"__module__": module})


def install():
    import pip._vendor.certifi
    import pip._vendor.packaging
    import pip._vendor.rich
    for name in ("rich", "packaging", "truststore", "certifi"):
        try:
            __import__(name)
        except ImportError:
            vendored = sys.modules.get(f"pip._vendor.{name}") or __import__(f"pip._vendor.{name}", fromlist=["x"])
            sys.modules[name] = vendored
    _yaml()
    _httpx()
    _openai()
    sys.meta_path.append(_Unused())
