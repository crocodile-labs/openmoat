### Security
- A command line or SQL text given to an MCP tool (`{"command": "cat ~/.ssh/id_rsa"}`) is checked against the deny rules, whatever the tool is called; nothing else about such a call changes ([#1010](https://github.com/crocodile-labs/openmoat/pull/1010)).
