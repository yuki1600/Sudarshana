import { useEffect, useRef, useState, type FormEvent } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { api, type FeedbackAccount, type FeedbackItem } from "./api";
import { backdropClose } from "./ChartDialogs";
import { ago, formatDateOrdinal } from "./format";
import { useAdmin, useKept } from "./hooks";

const day = (t: number) => { const d = new Date(t * 1000); return formatDateOrdinal(d.getFullYear(), d.getMonth() + 1, d.getDate()); };
const when = (t: number) => <span className="fb-when" data-tip={new Date(t * 1000).toLocaleString()}>{ago(t)}</span>;

/** The Feedback tab on the right edge, its word reading top to bottom. Everyone else writes a comment there (name and
 *  email optional); the owner reads them all. What is open and typed is kept over a refresh. */
export function Feedback() {
  const admin = useAdmin();
  const [open, setOpen] = useKept("feedback.open", false);
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const d = ref.current;
    if (open && d && !d.open) d.showModal(); else if (!open && d?.open) d.close();
  }, [open]);

  return (
    <>
      <button type="button" className="feedback-tab" onClick={() => setOpen(true)} aria-haspopup="dialog">Feedback</button>
      <dialog ref={ref} className={admin ? "dialog wide feedback" : "dialog feedback"} onClose={() => setOpen(false)} onClick={backdropClose} aria-labelledby="fb-title">
        {open && (admin ? <FeedbackList onClose={() => setOpen(false)} /> : <FeedbackForm onClose={() => setOpen(false)} />)}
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

/** The owner's list: every comment, newest first, each with the account it came from and that account's numbers. */
function FeedbackList({ onClose }: { onClose: () => void }) {
  const client = useQueryClient();
  const q = useQuery({ queryKey: ["feedback"], queryFn: api.feedback });
  const remove = async (f: FeedbackItem) => {
    if (!confirm("Delete this feedback? This can't be undone.")) return;
    await api.deleteFeedback(f.id).catch(() => {});
    client.invalidateQueries({ queryKey: ["feedback"] });
  };
  return (
    <>
      <h2 id="fb-title">Feedback{q.data ? ` · ${q.data.length}` : ""}</h2>
      <div className="fb-list">
        {q.isPending ? <p className="empty">Loading…</p>
          : q.isError ? <p role="alert" className="error">{q.error.message}</p>
            : !q.data.length ? <p className="empty">No feedback yet.</p>
              : q.data.map((f) => (
                <article key={f.id} className="fb-item">
                  <header>
                    <strong translate="no">{f.name || <span className="muted">No name given</span>}</strong>
                    {f.email && <a href={`mailto:${f.email}`} translate="no">{f.email}</a>}
                    {when(f.created)}
                    <button type="button" className="fb-delete" onClick={() => void remove(f)} data-tip="Delete this feedback" aria-label="Delete this feedback">×</button>
                  </header>
                  <p className="fb-comment">{f.comment}</p>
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
