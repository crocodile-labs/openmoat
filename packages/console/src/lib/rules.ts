// OpenMoat's rules as the facts list them (`@openmoat/facts/rules.json`, generated from the
// default policy and the built-in rule ids): a rule id's title and why it exists, in a
// sentence's case. A workspace's own rules are not listed: `null`.
import facts from '@openmoat/facts/rules.json';
import type { RuleCategory } from '../data/types';

/** OpenMoat's rule categories in the facts' order: the Policy library's groups and the new-rule form's choices. */
export const RULE_CATEGORIES: readonly RuleCategory[] = facts.categories as readonly RuleCategory[];

const BY_ID = new Map(facts.rules.map((rule) => [rule.id, rule]));

/** "reading your keys" → "Reading your keys". */
function sentence(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

/** The rule's title ("Reading or changing your keys …"), or `null`. */
export function ruleTitle(ruleId: string): string | null {
  const title = BY_ID.get(ruleId)?.title;
  return typeof title === 'string' && title !== '' ? sentence(title) : null;
}

/** Why the rule exists ("A key or token that leaves this machine …"), or `null`. */
export function ruleWhy(ruleId: string): string | null {
  const why = BY_ID.get(ruleId)?.why;
  return typeof why === 'string' && why !== '' ? `${sentence(why)}.` : null;
}
