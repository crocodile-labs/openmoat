// The lint rules of @openmoat/console. Besides the usual TypeScript, hooks and a11y
// rules, three are the package's own:
// - a screen (src/features/<name>/) never imports another screen's files, and code
//   outside src/features reaches a screen only through its index.ts;
// - no dangerouslySetInnerHTML, eval or new Function anywhere: every value from data is
//   rendered as text;
// - no inline style, except in src/components/charts/, where bar heights are computed.
import js from '@eslint/js';
import jsxA11y from 'eslint-plugin-jsx-a11y';
import reactHooks from 'eslint-plugin-react-hooks';
import globals from 'globals';
import tseslint from 'typescript-eslint';

const noHtmlInjection = [
  {
    selector: "JSXAttribute[name.name='dangerouslySetInnerHTML']",
    message: 'Render data as text; dangerouslySetInnerHTML is not used in the console.',
  },
  {
    selector: "MemberExpression[property.name='innerHTML']",
    message: 'Render data as text; innerHTML is not used in the console.',
  },
];
const noInlineStyle = {
  selector: "JSXAttribute[name.name='style']",
  message: 'Use @openmoat/ui classes or console.css; inline style is for computed chart geometry only.',
};

export default tseslint.config(
  { ignores: ['dist/', 'dist-local/', 'node_modules/'] },
  js.configs.recommended,
  ...tseslint.configs.recommended,
  jsxA11y.flatConfigs.recommended,
  {
    files: ['**/*.{ts,tsx}'],
    languageOptions: { globals: { ...globals.browser } },
    plugins: { 'react-hooks': reactHooks },
    rules: {
      ...reactHooks.configs.recommended.rules,
      'no-eval': 'error',
      'no-implied-eval': 'error',
      'no-new-func': 'error',
      'no-restricted-syntax': ['error', ...noHtmlInjection, noInlineStyle],
      '@typescript-eslint/consistent-type-imports': 'error',
      '@typescript-eslint/no-unused-vars': ['error', { argsIgnorePattern: '^_' }],
    },
  },
  {
    files: ['src/features/**/*.{ts,tsx}'],
    rules: {
      'no-restricted-imports': [
        'error',
        {
          patterns: [
            {
              regex: '^\\.\\./(?!\\.\\.)',
              message: 'A screen does not import another screen; move shared code to src/components or src/lib.',
            },
          ],
        },
      ],
    },
  },
  {
    files: ['src/**/*.{ts,tsx}'],
    ignores: ['src/features/**'],
    rules: {
      'no-restricted-imports': [
        'error',
        {
          patterns: [
            {
              regex: 'features/[^/]+/.+',
              message: "Reach a screen through its index.ts ('./features/<name>').",
            },
          ],
        },
      ],
    },
  },
  {
    files: ['src/components/charts/**/*.tsx'],
    rules: { 'no-restricted-syntax': ['error', ...noHtmlInjection] },
  },
  {
    files: ['test/**/*.{ts,tsx}', 'dev/**/*.{ts,tsx}', '*.config.{ts,js}'],
    languageOptions: { globals: { ...globals.node, ...globals.browser } },
  },
);
