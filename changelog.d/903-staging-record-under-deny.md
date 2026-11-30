### Fixed
- A send that a stricter rule already refuses, after a session collected files outside the project, keeps its `@staging-egress` detail in the audit log, so `openmoat report` counts it among staging sends; the detail was moved to the decision's context, which the log does not keep ([#903](https://github.com/crocodile-labs/openmoat/pull/903)).
