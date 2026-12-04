### Security
- The default policy denies agents reading or changing the organisation key an administrator installs for OpenMoat Cloud on Windows (`C:\ProgramData\OpenMoat\`), with backslashes or slashes and in any case, through the new hook-only rule `org-key-windows`; on macOS and Linux `kernel-self` already denies it ([#930](https://github.com/crocodile-labs/openmoat/pull/930)).
