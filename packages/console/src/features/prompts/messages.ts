// Prompt checks (F-5-20, ADR-154: PLANNED, off by default).
export const m = {
  title: 'Prompt checks',
  sub: 'Checked on the machine, deterministically, before the prompt reaches the model. The default is off.',
  back: 'Back to policies',
  addToDraft: (serial: number) => `Add to draft v${serial}`,
  added: {
    before: (serial: number) => `Added to draft v${serial}. Machines run it after they accept the bundle with`,
    command: 'openmoat team update',
    rollout: 'Rollout ›',
  },
  planned: 'Prompt checks are planned (ADR-154) and not built yet: nothing below is checked, and the controls show what each will set.',
  banner: 'The prompt never leaves the machine. Cloud receives the rule id and the verdict.',
  bannerLocal: 'The prompt never leaves the machine. This console receives the rule id and the verdict.',
  stage: {
    title: 'Stage',
    forDraft: (bundle: string, serial: number) => `Stage for draft ${bundle} v${serial}`,
    label: 'Stage',
    sub: 'Off: nothing is checked. Monitor: verdicts are counted, prompts go through. Enforce: review holds the prompt, deny stops it.',
    choice: { off: 'off', monitor: 'monitor', enforce: 'enforce' },
  },
  what: 'What to check',
  verdictLabel: (rule: string) => `Verdict for ${rule}`,
  verdict: { review: 'review', deny: 'deny' },
  /** ADR-154 decision 2's rules: deterministic detectors, never a model; the verdict each starts with. */
  rules: [
    { id: 'prompt-secret', title: 'Secrets in a prompt', detail: 'API keys and tokens', verdict: 'deny' },
    { id: 'prompt-private-key', title: 'Private keys in a prompt', detail: 'PEM and SSH private key blocks', verdict: 'deny' },
    { id: 'prompt-card', title: 'Card numbers', detail: 'numbers that pass the Luhn check', verdict: 'review' },
    { id: 'prompt-personal-data', title: 'Customer personal data', detail: 'e-mail addresses and IDs from your patterns', verdict: 'review' },
  ],
  hooks: {
    title: 'Prompt hooks by agent',
    caption: 'Which agents have a prompt hook',
    agent: 'Agent',
    state: 'State',
    hook: 'Hook',
    notWired: 'not wired yet',
    others: 'Every other agent',
    othersNote: 'not supported; tool calls are still checked',
  },
  /** The agents whose vendors name a prompt hook (ADR-154 decision 1). */
  candidates: [
    { agent: 'Claude Code', hook: 'UserPromptSubmit' },
    { agent: 'Codex', hook: 'UserPromptSubmit' },
    { agent: 'Cursor', hook: 'beforeSubmitPrompt' },
  ],
  week: {
    title: 'This week',
    empty: 'No counts yet',
    planned: 'After the hooks are wired: prompts held and denied, by rule id and verdict only.',
    denied: 'denied',
    warned: 'held',
  },
} as const;
