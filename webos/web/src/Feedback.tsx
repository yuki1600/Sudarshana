import { useEffect, useRef, useState, type FormEvent } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { api, type FeedbackAccount, type FeedbackItem, type FeedbackStatus, type UserLog } from "./api";
import { backdropClose } from "./ChartDialogs";
import { ago, formatDateOrdinal } from "./format";
import { useAdmin, useKept } from "./hooks";

const day = (t: number) => { const d = new Date(t * 1000); return formatDateOrdinal(d.getFullYear(), d.getMonth() + 1, d.getDate()); };
const when = (t: number) => <span className="fb-when" data-tip={new Date(t * 1000).toLocaleString()}>{ago(t)}</span>;

/** What the owner made of a comment: new until marked on hold, done or rejected. */
const STATUS: [FeedbackStatus, string][] = [["hold", "On hold"], ["done", "Done"], ["rejected", "Rejected"]];
const statusName = (s: FeedbackStatus) => STATUS.find(([k]) => k === s)?.[1] ?? "New";
/** The log's order: new ones first, then those on hold, the done and rejected last; newest first within each. */
const RANK: Record<FeedbackStatus, number> = { new: 0, hold: 1, done: 2, rejected: 2 };
/** The owner's three views: the log of everyone's feedback, the accounts and their sign-ins, and the form as everyone
 *  else sees it. */
type View = "log" | "users" | "user";
const VIEWS: [View, string][] = [["log", "Feedback log"], ["users", "User logs"], ["user", "Feedback"]];

/** The Feedback tab on the right edge, its word reading top to bottom. Everyone else writes a comment there (name and
 *  email optional); the owner reads them all in the log, marks each on hold, done or rejected, sees every account in the
 *  user logs, and can switch to the form as everyone else sees it. What is open, typed and chosen is kept over a refresh. */
export function Feedback() {
  const owner = useAdmin();
  const [kept, setView] = useKept<View>("feedback.view", "log");
  const view: View = owner ? kept : "user";
  const [open, setOpen] = useKept("feedback.open", false);
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const d = ref.current;
    if (open && d && !d.open) d.showModal(); else if (!open && d?.open) d.close();
  }, [open]);

  return (
    <>
      <button type="button" className="feedback-tab" onClick={() => setOpen(true)} aria-haspopup="dialog">Feedback</button>
      <dialog ref={ref} className={view === "user" ? "dialog feedback" : "dialog wide feedback"} onClose={() => setOpen(false)} onClick={backdropClose}
        {...view === "user" ? { "aria-labelledby": "fb-title" } : { "aria-label": VIEWS.find(([v]) => v === view)?.[1] }}>
        {open && owner && (
          <div className="seg fb-view" role="radiogroup" aria-label="Show">
            {VIEWS.map(([v, name]) => (
              <button key={v} type="button" role="radio" aria-checked={view === v} aria-selected={view === v} onClick={() => setView(v)}>{name}</button>
            ))}
          </div>
        )}
        {open && (view === "log" ? <FeedbackLog onClose={() => setOpen(false)} />
          : view === "users" ? <UserLogs onClose={() => setOpen(false)} /> : <FeedbackForm onClose={() => setOpen(false)} />)}
      </dialog>
    </>
  );
}

function FeedbackForm({ onClose }: { onClose: () => void }) {
  const [name, setName] = useKept("feedback.name", "");
  const [email, setEmail] = useKept("feedback.email", "");
  const [comment, setComment] = useKept("feedback.comment", "");
  const [sent, setSent] = useKept("feedback.sent", false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const close = () => { setSent(false); onClose(); };

  const send = async (e: FormEvent) => {
    e.preventDefault();
    setBusy(true); setError("");
    try {
      await api.sendFeedback(name, email, comment);
      setComment(""); setSent(true);
    } catch (err) { setError((err as Error).message); } finally { setBusy(false); }
  };

  if (sent) return (
    <>
      <h2 id="fb-title">Thank you</h2>
      <p className="fb-thanks">Your feedback was sent. It helps make Sudarshana better.</p>
      <menu><button type="button" onClick={() => setSent(false)}>Write more</button><button type="button" className="primary" onClick={close}>Close</button></menu>
    </>
  );
  return (
    <form onSubmit={send}>
      <h2 id="fb-title">Feedback</h2>
      <div className="fb-who">
        <label>Name (optional)<input value={name} maxLength={100} autoComplete="name" onChange={(e) => setName(e.target.value)} /></label>
        <label>Email (optional)<input type="email" value={email} maxLength={254} autoComplete="email" onChange={(e) => setEmail(e.target.value)} /></label>
      </div>
      <label>Feedback, comments or suggestions
        <textarea value={comment} rows={7} maxLength={5000} required placeholder="What works, what doesn't, what you'd like to see…" onChange={(e) => setComment(e.target.value)} />
      </label>
      {error && <p role="alert" className="error">{error}</p>}
      <menu><button type="button" onClick={close}>Cancel</button><button type="submit" className="primary" disabled={busy || !comment.trim()}>{busy ? "Sending…" : "Send"}</button></menu>
    </form>
  );
}

/** The owner's log: the counts (Total, New, On hold, Done, Rejected; each a filter), then every comment, the new ones
 *  first and the done and rejected last, each with the account it came from and that account's numbers, and its
 *  buttons On hold / Done / Reject (pressing the one it has makes it new again). */
function FeedbackLog({ onClose }: { onClose: () => void }) {
  const client = useQueryClient();
  const q = useQuery({ queryKey: ["feedback"], queryFn: api.feedback });
  const [show, setShow] = useKept<FeedbackStatus | "all">("feedback.log", "all");
  const all = q.data ?? [];
  const rows = (show === "all" ? all : all.filter((f) => f.status === show)).slice()
    .sort((x, y) => RANK[x.status] - RANK[y.status] || y.created - x.created || y.id - x.id);
  const counts: [FeedbackStatus | "all", string][] = [["all", "Total"], ["new", "New"], ...STATUS];
  const count = (k: FeedbackStatus | "all") => k === "all" ? all.length : all.filter((f) => f.status === k).length;
  const setStatus = async (f: FeedbackItem, status: FeedbackStatus) => {
    client.setQueryData<FeedbackItem[]>(["feedback"], (d) => d?.map((x) => x.id === f.id ? { ...x, status, statusAt: Date.now() / 1000 } : x));
    await api.setFeedbackStatus(f.id, status).catch(() => {});
    client.invalidateQueries({ queryKey: ["feedback"] });
  };
  const remove = async (f: FeedbackItem) => {
    if (!confirm("Delete this feedback? This can't be undone.")) return;
    await api.deleteFeedback(f.id).catch(() => {});
    client.invalidateQueries({ queryKey: ["feedback"] });
  };
  return (
    <>
      <div className="fb-counts" role="radiogroup" aria-label="Show">
        {counts.map(([k, name]) => (
          <button key={k} type="button" role="radio" aria-checked={show === k} className={`fb-${k}`} onClick={() => setShow(k)}><span>{name}</span><b>{count(k)}</b></button>
        ))}
      </div>
      <div className="fb-list">
        {q.isPending ? <p className="empty">Loading…</p>
          : q.isError ? <p role="alert" className="error">{q.error.message}</p>
            : !rows.length ? <p className="empty">{show === "all" ? "No feedback yet." : `None ${statusName(show).toLowerCase()}.`}</p>
              : rows.map((f) => (
                <article key={f.id} className={`fb-item fb-is-${f.status}`}>
                  <header>
                    <strong translate="no">{f.name || <span className="muted">No name given</span>}</strong>
                    {f.email && <a href={`mailto:${f.email}`} translate="no">{f.email}</a>}
                    {when(f.created)}
                    <span className={`fb-mark fb-${f.status}`} data-tip={f.statusAt ? `Marked ${new Date(f.statusAt * 1000).toLocaleString()}` : "Not marked yet"}>{statusName(f.status)}</span>
                    <button type="button" className="fb-delete" onClick={() => void remove(f)} data-tip="Delete this feedback" aria-label="Delete this feedback">×</button>
                  </header>
                  <p className="fb-comment">{f.comment}</p>
                  <div className="seg fb-status" role="group" aria-label="Mark">
                    {STATUS.map(([k, name]) => (
                      <button key={k} type="button" className={`fb-${k}`} aria-pressed={f.status === k} aria-selected={f.status === k}
                        data-tip={f.status === k ? "Make it new again" : undefined}
                        onClick={() => void setStatus(f, f.status === k ? "new" : k)}>{k === "rejected" ? "Reject" : name}</button>
                    ))}
                  </div>
                  {f.account ? <AccountFacts a={f.account} /> : <p className="fb-account muted">The account was deleted.</p>}
                </article>
              ))}
      </div>
      <menu><button type="button" className="primary" onClick={onClose}>Close</button></menu>
    </>
  );
}

function AccountFacts({ a }: { a: FeedbackAccount }) {
  const stats: [string, number | string, string][] = [
    ["Saved", a.saved, "Charts saved in the cloud"],
    ["Open", a.open, "Charts open in the app now"],
    ["Recent", a.recent, "Charts in the recent list"],
    ["Shared", `${a.sharedOut} / ${a.sharedIn}`, "Charts shared with others / shared with them"],
    ["Life facts", a.facts, "Charts with life facts entered"],
    ["Feedback", a.sent, "Feedback sent in all"],
  ];
  return (
    <div className="fb-account">
      <p>
        <span translate="no">{a.name}</span>{a.username && <span className="muted" translate="no"> @{a.username}</span>}
        {" · "}<span translate="no">{a.email}</span>{a.verified && <span className="muted" data-tip="Its email was confirmed by a sign-in provider"> ✓</span>}
        {" · "}{a.signIn}
        {" · "}Joined {day(a.joined)}
        {a.lastSeen && <>{" · "}Last signed in {when(a.lastSeen)}</>}
      </p>
      <dl className="fb-stats">
        {stats.map(([k, v, tip]) => <div key={k} data-tip={tip}><dt>{k}</dt><dd>{v}</dd></div>)}
      </dl>
    </div>
  );
}

const WEEK = 7 * 24 * 3600;

/** The owner's user logs: the totals (accounts, sign-ins still active, signed in this week, charts saved), then every
 *  account, the latest signed in first: its name, @username and email, then its numbers in small boxes. A sign-in stays
 *  active until its sign-out or 30 days; the app keeps no record of older ones. */
function UserLogs({ onClose }: { onClose: () => void }) {
  const q = useQuery({ queryKey: ["accounts"], queryFn: api.accounts });
  const all = q.data ?? [];
  const now = Date.now() / 1000;
  const sum = (f: (a: UserLog) => number) => all.reduce((n, a) => n + f(a), 0);
  const totals: [string, number, string][] = [
    ["Accounts", all.length, "Accounts made"],
    ["Active sign-ins", sum((a) => a.active), "Sign-ins not yet signed out or 30 days old, all accounts"],
    ["Signed in this week", all.filter((a) => a.lastSeen && now - a.lastSeen < WEEK).length, "Accounts with a sign-in in the last 7 days"],
    ["Saved charts", sum((a) => a.saved), "Charts saved in the cloud, all accounts"],
  ];
  return (
    <>
      <dl className="fb-counts ul-totals">
        {totals.map(([k, v, tip]) => <div key={k} data-tip={tip}><dt>{k}</dt><dd>{v}</dd></div>)}
      </dl>
      <div className="fb-list">
        {q.isPending ? <p className="empty">Loading…</p>
          : q.isError ? <p role="alert" className="error">{q.error.message}</p>
            : !all.length ? <p className="empty">No accounts yet.</p>
              : all.map((a) => (
                <article key={a.id} className="fb-item">
                  <header>
                    <strong translate="no">{a.name}</strong>
                    {a.username && <span className="muted" translate="no">@{a.username}</span>}
                    <a href={`mailto:${a.email}`} translate="no">{a.email}</a>
                    {a.verified && <span className="muted" data-tip="Its email was confirmed by a sign-in provider">✓</span>}
                    {a.admin && <span className="fb-when">Admin</span>}
                  </header>
                  <dl className="fb-stats ul-stats">
                    <div data-tip={new Date(a.created * 1000).toLocaleString()}><dt>Account created</dt><dd>{day(a.created)}</dd></div>
                    <div data-tip="How the account signs in"><dt>Sign-in</dt><dd>{a.signIn}</dd></div>
                    <div data-tip="Sign-ins not yet signed out or 30 days old"><dt>Still active</dt><dd>{a.active}</dd></div>
                    <div data-tip={a.lastSeen ? new Date(a.lastSeen * 1000).toLocaleString() : "No sign-in in the last 30 days"}>
                      <dt>Latest sign-in</dt><dd>{a.lastSeen ? ago(a.lastSeen) : "None"}</dd></div>
                    <div data-tip="Charts saved in the cloud"><dt>Saved charts</dt><dd>{a.saved}</dd></div>
                  </dl>
                </article>
              ))}
      </div>
      <menu><button type="button" className="primary" onClick={onClose}>Close</button></menu>
    </>
  );
}
