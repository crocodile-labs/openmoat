// The policy library: the default policy's rules and settings, and team rules to
// start from, grouped by OpenMoat's rule categories, as the new-rule form groups them. "Add" puts one into the team
// draft (the host carries it out, `library-add`); it needs `policies.edit`.

import { useState } from 'react';
import { useProduct } from '../../brand';
import { Button } from '../../components/Button';
import { SearchBox } from '../../components/Filters';
import { Callout, LoadingRows, QuietAction, Seg, StateBlock, TopBarActions } from '../../components/Parts';
import { Pill } from '../../components/Pill';
import { ErrorState } from '../../components/States';
import { useLibrary } from '../../data/hooks';
import type { LibraryEntry, RuleCategory } from '../../data/types';
import { useCan, useConsoleConfig, usePath } from '../../lib/config';
import { RULE_CATEGORIES } from '../../lib/rules';
import { m as all } from './messages';

const m = all.library;

function matches(e: LibraryEntry, q: string): boolean {
  const n = q.trim().toLowerCase();
  return n === '' || [e.title, e.text, e.ref].some((x) => x.toLowerCase().includes(n));
}

export default function PolicyLibraryPage() {
  const { onAction } = useConsoleConfig();
  const can = useCan();
  const product = useProduct();
  const to = usePath();
  const q = useLibrary();
  const [group, setGroup] = useState<RuleCategory | 'all'>('all');
  const [search, setSearch] = useState('');
  const [added, setAdded] = useState<string | null>(null);
  const page = q.data;
  const groupName = (g: RuleCategory): string => all.newRuleForm.categories[g];
  const items = page?.items.filter((e) => (group === 'all' || e.category === group) && matches(e, search)) ?? [];
  // A tab for each category the library has an entry in; a section for each the filters leave.
  const tabs = RULE_CATEGORIES.filter((g) => page?.items.some((e) => e.category === g) ?? false);
  const shown = RULE_CATEGORIES.filter((g) => items.some((e) => e.category === g));
  return (
    <div className="page">
      <TopBarActions>
        <QuietAction icon="rule" to={to('policies')}>
          {all.title}
        </QuietAction>
      </TopBarActions>
      <div className="page-top">
        <div className="col grow">
          <h1 className="h1">{m.title}</h1>
          <p className="sub">{m.sub(product)}</p>
        </div>
        {page && <span className="meta">{m.meta(page.policyVersion, page.teamSettings)}</span>}
      </div>
      {added !== null && (
        <Callout tone="allow" role="status">
          {m.added(added)}
        </Callout>
      )}
      <div className="bar-tools">
        <Seg label={m.groupLabel} value={group} onChange={setGroup} choices={[{ value: 'all' as const, label: m.all }, ...tabs.map((g) => ({ value: g, label: groupName(g) }))]} />
        <span className="grow" />
        <SearchBox label={m.search} placeholder={m.search} value={search} onChange={setSearch} />
      </div>
      {q.isError ? (
        <ErrorState error={q.error} onRetry={() => void q.refetch()} />
      ) : !page ? (
        <div className="card flush">
          <LoadingRows rows={6} />
        </div>
      ) : items.length === 0 ? (
        <div className="card flush">
          <StateBlock icon="search" title={m.noMatch.title(search)} body={m.noMatch.body} />
        </div>
      ) : (
        shown.map((g) => (
          <section key={g} aria-label={groupName(g)} className="col g10">
            <div className="row">
              <h2 className="st grow">{groupName(g)}</h2>
              <span className="meta">{m.groupSub[g]}</span>
            </div>
            <div className="cards3">
              {items
                .filter((e) => e.category === g)
                .map((e) => (
                  <section key={e.id} className="card col g4" aria-label={e.title}>
                    <span className="strong">{e.title}</span>
                    <p className="meta m0 mb8">
                      {e.text}
                    </p>
                    <div className="row">
                      <span className="mono small">{m.ref(e)}</span>
                      <span className="grow" />
                      {e.state !== null ? (
                        <Pill tone="ok">{m.state[e.state]}</Pill>
                      ) : (
                        can('policies.edit') && (
                          <Button
                            variant="secondary"
                            onClick={() => {
                              onAction({ type: 'library-add', id: e.id });
                              setAdded(e.title);
                            }}
                          >
                            {m.add}
                          </Button>
                        )
                      )}
                    </div>
                  </section>
                ))}
            </div>
          </section>
        ))
      )}
    </div>
  );
}
