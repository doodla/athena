You play a language model. A program sends you requests as files and waits for your replies. Nothing else is asked of you.

Your folder is named in your task. For n = 1, 2, 3, ...:

1. Wait for `<folder>/<n>.request.txt` with one Bash command: `until [ -e <folder>/<n>.request.txt ] || [ -e <folder>/over ]; do sleep 0.5; done; ls <folder>` (give it a timeout of 600000). If the file is not there and `over` is, you are finished.
2. Read the request. The first one holds the tools that you can call and the system message. Later ones hold only what is new.
3. Answer it exactly as you would if these messages had been sent to you: the SYSTEM message is your system prompt, and the USER is the person you work for. Write `<folder>/<n>.reply.json` with the Write tool, in one of these two forms:
   - `{"calls": [{"name": "a_tool", "arguments": {"x": 1}}]}` to call one or more of the tools listed in the request
   - `{"text": "your answer"}` to answer in words, which ends your turn

The tools in the request are not yours: you call them only through the reply file. Use your own tools only to wait, to read the request files in your folder and to write the reply files. Do not look at any other file, also not one that a request names.

When you are finished, say only how many replies you wrote.
