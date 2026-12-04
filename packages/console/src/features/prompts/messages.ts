export const m = {
  title: 'Prompt checks',
  coming: 'Coming with ADR-154',
  sub: 'Checked on the machine, deterministically, before the prompt reaches the model',
  back: 'Back to policies',
  banner: 'The prompt never leaves the machine.',
  bannerRest: 'Cloud receives the rule id and the verdict.',
  bannerLocal: 'This console receives the rule id and the verdict.',
  what: 'What to check',
  verdictLabel: (rule: string) => `Verdict for ${rule}: not available until ADR-154 is built`,
  verdict: { off: 'Off', review: 'Warn', deny: 'Deny' },
  /** ADR-154 decision 2's rules: deterministic detectors, never a model. */
  rules: [
    { id: 'prompt-secret', title: 'Secrets in a prompt', detail: 'tokens and keys the audit log masks, and brokered secrets’ values' },
    { id: 'prompt-private-key', title: 'Private keys', detail: 'a PEM or OpenSSH private key block' },
    { id: 'prompt-card', title: 'Card numbers', detail: 'numbers that pass the card check (prefix, length, Luhn)' },
    { id: 'prompt-personal-data', title: 'Many e-mail addresses', detail: 'ten or more distinct addresses in one prompt' },
  ],
  hooks: {
    title: 'Prompt hooks by agent',
    caption: 'Which agents have a prompt hook OpenMoat could use',
    agent: 'Agent',
    state: 'State',
    hook: 'Hook',
    toBeWired: 'to be wired',
    notSupported: 'not supported yet',
    others: 'Every other agent',
    othersNote: 'tool calls are still checked',
  },
  /** The agents whose vendors name a prompt hook (ADR-154 decision 1), each to be confirmed when its adapter is written. */
  candidates: [
    { agent: 'Claude Code', hook: 'UserPromptSubmit' },
    { agent: 'Codex', hook: 'UserPromptSubmit' },
    { agent: 'Cursor', hook: 'beforeSubmitPrompt' },
  ],
  week: {
    title: 'This week',
    planned: 'After the hooks are wired: counts of denied and warned prompts, rule id and verdict only.',
    denied: 'denied',
    warned: 'warned',
    stage: { off: 'Stage: off', monitor: 'Stage: monitor only', enforce: 'Stage: enforce' },
  },
} as const;
