### Security
- Gemini CLI and Qwen Code on Windows: when OpenMoat's hook is killed, its hook command now says why it blocks. It exited 2 without a word, which Gemini CLI reads as no answer and runs the call. Run `openmoat init` again to update an existing hook ([#9999](https://github.com/crocodile-labs/openmoat/pull/9999)).
