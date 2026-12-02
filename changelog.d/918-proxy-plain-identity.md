### Fixed
- On plain HTTP, `openmoat proxy` now asks for `Accept-Encoding: identity` in a request a brokered secret's value was put into, in place of the client's codings, as it already did in a terminated tunnel, so the answer it searches for the value comes back uncompressed from a server that honours the request ([#918](https://github.com/crocodile-labs/openmoat/pull/918)).
