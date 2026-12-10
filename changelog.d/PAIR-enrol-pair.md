### Added
- `openmoat cloud enrol <org> --pair <code>`: the command Cloud's onboarding page shows. No browser opens and nothing is asked; you approve this machine on that page, and it starts sending metadata at once, without `openmoat doctor --accept`. The command accepts only the Cloud sink it wrote: `delivery.yaml` alone, and only when the file held no other change you had not accepted; anything else stays for `openmoat doctor`. The code works once, for ten minutes; a used or expired one says so and how to start again. It still refuses to run from an agent or without a terminal (ADR-163). The protocol's `EnrolStart` gains the optional `pair_code`.

### Changed
- `openmoat cloud enrol` in a browser prints the sign-in page's full address on its own line, and says to use the browser where you are signed in to OpenMoat, copying the address there if a different browser opened.
