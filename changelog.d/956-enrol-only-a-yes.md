### Fixed
- `openmoat cloud enrol`: `Continue? [Y/n]` enrols only on Enter, `y` or `yes`, as `openmoat init` does. Any other answer, such as a typo or the next command typed before the question showed, now stops, revokes the token Cloud issued and keeps nothing. Before, anything but `n` or `no` enrolled the machine ([#956](https://github.com/crocodile-labs/openmoat/pull/956)).
