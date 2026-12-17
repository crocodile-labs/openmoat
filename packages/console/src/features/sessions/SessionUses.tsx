// A session's MCP calls (board 92), files written (board 93) and tokens (board 95). Names
// show only where the host sent them (a full-text machine, a viewer allowed its text);
// otherwise the count alone. A file's contents are never recorded.

import { useState } from 'react';
import { useProduct } from '../../brand';
import type { ModelTokens, NamedUse, SessionDetail, TokenCounts } from '../../data/types';
import { formatCount, formatHm, formatTokens } from '../../lib/format';
import { isModelName } from '../../lib/ids';
import { common } from '../../messages';
import { m } from './messages';
import { byServer, filesOf, mcpCallsOf } from './uses';

const d = m.detail;
/** How many files the list shows before "+N more". */
const FILES_SHOWN = 5;
const TOKEN_KINDS = ['input', 'output', 'cached', 'reasoning'] as const satisfies readonly (keyof TokenCounts)[];

/**
 * A model's tokens as the board totals them: input and output (cached input is part of
 * input, reasoning part of output); `null` when the agent reported neither.
 */
function modelTotal(u: ModelTokens): number | null {
  return u.input === null && u.output === null ? null : (u.input ?? 0) + (u.output ?? 0);
}

function Use({ u, line }: { readonly u: NamedUse; readonly line: (n: string, at: string) => string }) {
  return (
    <li className="ss-fl">
      <code className="ss-code">{u.name}</code>
      <span className="ss-end">{line(formatCount(u.calls), formatHm(u.lastAt))}</span>
    </li>
  );
}

export function SessionMcp({ s }: { readonly s: SessionDetail }) {
  const x = d.mcp;
  const calls = mcpCallsOf(s);
  const servers = s.mcpTools === undefined ? null : byServer(s.mcpTools);
  return (
    <>
      {servers === null || servers.length === 0 ? (
        <section className="ss-cd">
          <p className="ss-cdfoot ss-pad">{calls === 0 ? x.none : x.noNames(formatCount(calls))}</p>
        </section>
      ) : (
        servers.map((srv) => (
          <section key={srv.server ?? ''} className="ss-cd" aria-label={srv.server ?? x.otherServer}>
            <h2 className="ss-cdh">
              {srv.server === null ? x.otherServer : <code className="ss-code">{srv.server}</code>}
              <span className="ss-end">{x.calls(formatCount(srv.calls))}</span>
            </h2>
            <ul className="plain-list">
              {srv.tools.map((t) => (
                <Use key={t.name} u={t} line={x.last} />
              ))}
            </ul>
          </section>
        ))
      )}
      <p className="ss-foot">{x.foot}</p>
    </>
  );
}

export function SessionFiles({ s }: { readonly s: SessionDetail }) {
  const p = useProduct();
  const x = d.files;
  const [all, setAll] = useState(false);
  const names = s.files.names;
  const shown = names === undefined ? [] : all ? names : names.slice(0, FILES_SHOWN);
  const rest = (names?.length ?? 0) - shown.length;
  return (
    <>
      <section className="ss-cd" aria-labelledby="ss-files">
        <h2 id="ss-files" className="ss-cdh">
          {x.title}
          <span>{names === undefined ? x.writes(formatCount(s.files.written)) : x.count(formatCount(filesOf(s)), formatCount(s.files.written))}</span>
        </h2>
        {names === undefined || names.length === 0 ? (
          <p className="ss-cdfoot ss-pad">{s.files.written === 0 ? x.none : x.noNames(formatCount(s.files.written))}</p>
        ) : (
          <ul className="plain-list">
            {shown.map((u) => (
              <Use key={u.name} u={u} line={x.last} />
            ))}
            {rest > 0 && (
              <li className="ss-fl">
                <button type="button" className="link-button" onClick={() => setAll(true)}>
                  {x.more(formatCount(rest))}
                </button>
              </li>
            )}
          </ul>
        )}
      </section>
      <p className="ss-foot">{x.foot(p)}</p>
    </>
  );
}

export function SessionTokens({ s }: { readonly s: SessionDetail }) {
  const x = d.tokens;
  const usage = s.usage;
  const models = (usage?.byModel ?? []).filter((u) => isModelName(u.model));
  return (
    <>
      {usage !== null && (
        <dl className="ss-kp ss-kp-4" aria-label={x.label}>
          {TOKEN_KINDS.map((k) => (
            <div key={k}>
              <dt>{x[k]}</dt>
              <dd>{usage[k] === null ? common.none : formatTokens(usage[k])}</dd>
            </div>
          ))}
        </dl>
      )}
      {models.length > 0 && (
        <section className="ss-cd" aria-labelledby="ss-bymodel">
          <h2 id="ss-bymodel" className="ss-cdh">
            {x.byModel}
          </h2>
          <ul className="plain-list">
            {models.map((u) => {
              const total = modelTotal(u);
              return (
                <li key={u.model} className="ss-fl">
                  <code className="ss-code">{u.model}</code>
                  <span className="ss-end">{total === null ? common.none : x.modelTotal(formatTokens(total))}</span>
                </li>
              );
            })}
          </ul>
        </section>
      )}
      <p className="ss-foot">{x.foot}</p>
    </>
  );
}
