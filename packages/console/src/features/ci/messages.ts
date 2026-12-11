// CI runs.
export const m = {
  title: 'CI runs',
  sub: 'The merge check’s results in CI: which rules passed or failed on each run',
  planned: 'Planned',
  plannedLine: 'Sharing merge-check results from CI runners is planned.',
  empty: { title: 'No merge-check runs yet', body: 'Results show here after the first pull request runs the check on a runner that shares them.' },
  steps: {
    title: 'Start in two steps',
    one: 'Add the GitHub Action to the repository',
    oneSub: 'It runs the merge check on each pull request. Other CI can run the command.',
    command: 'openmoat policy check-diff',
    two: 'Let the runner share the result',
    twoSub: 'In the runner’s delivery.yaml, add share: check_diff. Only pass or fail per rule id and a keyed hash of the repository are sent.',
    how: 'How the merge check works',
  },
  /** Under the brand's documentation. */
  guidePage: 'merge-check/',
  cols: { repo: 'Repository', when: 'When', result: 'Result', rules: 'Rules' },
  result: { pass: 'pass', fail: 'fail' },
  allPass: 'all rules pass',
  caption: 'Merge-check runs',
} as const;
