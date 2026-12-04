### Security
- The default policy denies `openmoat cloud enrol` and `openmoat cloud leave` to agents (`kernel-self`), by name and by path; both also refuse without a terminal or with an agent among their parents ([#930](https://github.com/crocodile-labs/openmoat/pull/930)).
