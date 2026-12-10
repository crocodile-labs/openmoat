### Fixed

- `openmoat cloud enrol` names a Mac by its network name from Sharing settings (`maya-macbook-air`), not by `hostname`, which is often the address the network handed out; a name that is only an address is never sent, so the approval page no longer asks "Approve 192 for …?" ([#958](https://github.com/crocodile-labs/openmoat/pull/958)).
