import { createContext, useCallback, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { cancelJob, listJobs, onJobChanged, previewAction, resumeJob, startJob,
  type ActionPreview, type ActionRequest, type Job, type JobErrorCode } from "./jobs";
import { connect, connected, disconnect, type Source } from "./library";
import { composition, scopeLabel } from "./scope";
import "./activity.css";

const errors: Record<JobErrorCode, string> = {
  missingKey: "Connect a key in Settings.", keyring: "Unlock your keyring and check again.",
  invalidKey: "Check or replace your key.", denied: "Permission denied.",
  credits: "Check your credit balance.", rateLimited: "Sarvam is limiting requests.",
  offline: "Connection unavailable.", timeout: "The request timed out.",
  incomplete: "The response was incomplete.", invalidScope: "Review the action again.",
  busy: "The job changed or is already running.", storage: "Check local storage.",
  unknownOutcome: "Sarvam did not confirm the outcome.",
};
export function explain(error: unknown) {
  const code = (error as {code?: JobErrorCode})?.code;
  return code && Object.prototype.hasOwnProperty.call(errors, code) ? errors[code] : "Could not complete the action.";
}

type ActivityState = {
  jobs: Job[];
  testId: string;
  setTestId: (id: string) => void;
  documents: Source[];
  receive: (job: Job) => void;
  warning: string;
  refresh: () => void;
};
const ActivityContext = createContext<ActivityState | null>(null);
export function useActivity() {
  return useContext(ActivityContext)!;
}

export function ActivityProvider({ children, documents }: { children: ReactNode; documents: Source[] }) {
  const [testId, setTestId] = useState("");
  const [jobs, setJobs] = useState<Job[]>([]);
  const [warning, setWarning] = useState("");
  const receive = useCallback((job: Job) => {
    setJobs(previous => {
      const old = previous.find(item => item.id === job.id);
      if (old && old.version > job.version) return previous;
      return [job, ...previous.filter(item => item.id !== job.id)];
    });
  }, []);
  const refresh = useCallback(async () => {
    try {
      (await listJobs()).forEach(receive);
      setWarning("");
    } catch {
      setWarning("Could not load external activity.");
    }
  }, [receive]);
  useEffect(() => {
    let closed = false;
    const subscription = onJobChanged(receive);
    void subscription.then(() => {
      if (closed) return;
      void refresh();
    }, async () => {
      if (closed) return;
      await refresh();
      setWarning("Live updates unavailable.");
    });
    window.addEventListener("online", refresh);
    return () => {
      closed = true;
      void subscription.then(stop => stop(), () => {});
      window.removeEventListener("online", refresh);
    };
  }, [receive, refresh]);
  return <ActivityContext.Provider value={{jobs, testId, setTestId, documents, receive, warning, refresh}}>
    {children}
  </ActivityContext.Provider>;
}

export function active(job: Job) {
  return job.state === "queued" || job.externalActive;
}

function JobLine({job}: {job: Job}) {
  const {receive, documents, refresh} = useActivity();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const {scope, state} = job;
  const pausedComposition = composition(scope) && !job.externalActive && state === "fetching";
  const resume = pausedComposition || (scope.kind === "ocr" && !job.externalActive &&
    (state === "submitted" || state === "fetching"));
  const doc = "documentId" in scope ? documents.find(d => d.id === scope.documentId) : undefined;
  const title = composition(scope) ? (doc?.title ?? "Composition") + " · " + scopeLabel(scope, doc)
    : scope.kind === "ocr"
    ? (doc?.title ?? "PDF") + " · Page " + scope.page
    : "Connection test";
  async function change(action: typeof cancelJob) {
    setBusy(true);
    setError("");
    try {
      receive(await action(job.id));
    } catch (reason) {
      setError(explain(reason));
      refresh();
    } finally {
      setBusy(false);
    }
  }
  return <li data-state={state}>
    <div className="job-line">
      <strong>{title}</strong>
      <span role="status">{state}{job.externalActive && " · Sarvam active"}{resume && " · paused"}</span>
      {resume && <button disabled={busy} onClick={() => change(resumeJob)}>Resume</button>}
      {(active(job) || resume) && <button disabled={busy} onClick={() => change(cancelJob)}>Cancel</button>}
    </div>
    {active(job) && <progress aria-label={title} />}
    {active(job) && <p>Cancel stops local work. Sent requests may still incur charges.</p>}
    {pausedComposition && <p>Resume continues from the saved pass. Sarvam may use credits.
      {scope.intention && " Reading intention · " + scope.intention}</p>}
    {resume && !pausedComposition && <p>Resume checks the existing OCR job without sending the page again.</p>}
    {state === "uncertain" && <p>May already have been charged. Check Sarvam before taking further action. This job won’t be resent.</p>}
    {state === "cancelled" && <p>Stopped locally. Sarvam may still process or charge for a sent request.</p>}
    {job.errorCode && state !== "uncertain" && <p>{errors[job.errorCode]}</p>}
    {error && <p role="alert">{error}</p>}
  </li>;
}

export function ActivityPill({externalOnly = false, onlyActive = false}: {
  externalOnly?: boolean; onlyActive?: boolean;
} = {}) {
  const {jobs} = useActivity();
  const running = jobs.filter(job => externalOnly || onlyActive ? job.externalActive : active(job)).length;
  const recovery = jobs.some(job => job.state === "uncertain" || job.state === "failed");
  const ref = useRef<HTMLDetailsElement>(null);
  useEffect(() => {
    function outside(event: PointerEvent) {
      if (ref.current && !ref.current.contains(event.target as Node)) ref.current.open = false;
    }
    window.addEventListener("pointerdown", outside);
    return () => window.removeEventListener("pointerdown", outside);
  }, []);
  const paused = !externalOnly && jobs.some(job => !job.externalActive && job.state === "fetching");
  if (!running && (onlyActive || (!recovery && !paused))) return null;
  return <details className="activity micro" ref={ref} onKeyDown={e => {
    if (e.key === "Escape") {
      e.currentTarget.open = false;
      e.currentTarget.querySelector("summary")?.focus();
      e.stopPropagation();
    }
  }}>
    <summary className="glass" aria-label="External activity">
      <span role="status">{running ? running + " active" : "Review activity"}</span>
    </summary>
    <Activity expanded />
  </details>;
}

export function Activity({expanded = false}: {expanded?: boolean}) {
  const {jobs, warning, refresh} = useActivity();
  const running = jobs.filter(active).length;
  if (!jobs.length && !warning) return expanded ? <p role="status">No external activity yet.</p> : null;
  const paused = jobs.some(job => !job.externalActive && job.state === "fetching" && composition(job.scope));
  const status = running ? running + " active" : paused ? "Composition paused" : jobs[0]?.state;
  const content = <>
    {warning && <p role="alert">{warning} <button onClick={refresh}>Refresh</button></p>}
    <ul>{jobs.map(job => <JobLine key={job.id} job={job} />)}</ul>
  </>;
  return expanded ? <div className="activity">{content}</div> :
    <details className="activity">
      <summary>External activity <span role="status">{status}</span></summary>
      {content}
    </details>;
}

type Request = Extract<ActionRequest, {kind: "test" | "ocr"}>;
export function Invitation({request}: {request: Request}) {
  const {jobs, receive, setTestId} = useActivity();
  const [preview, setPreview] = useState<ActionPreview>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [missing, setMissing] = useState(false);
  const test = request.kind === "test";
  const prior = jobs.filter(({scope}) => test ? scope.kind === "test" :
    scope.kind === "ocr" && scope.documentId === request.documentId && scope.page === request.page);
  const blocked = prior.some(job => active(job) || (!test &&
    ["uncertain", "submitted", "fetching", "completed"].includes(job.state)));

  async function review() {
    setBusy(true);
    setError("");
    try {
      if (!test && !(await connected())) {
        setMissing(true);
        return;
      }
      const next = await previewAction(request);
      const {scope} = next;
      if (next.provider !== "Sarvam" || !next.mayCost || !(test ? scope.kind === "test" :
        scope.kind === "ocr" && scope.documentId === request.documentId && scope.page === request.page))
        throw Error();
      setPreview(next);
    } catch (reason) {
      setError(test ? explain(reason) : "Cannot prepare this page. Check the keyring in Settings and page eligibility.");
    } finally {
      setBusy(false);
    }
  }
  async function confirm(grant: string) {
    setPreview(undefined);
    setBusy(true);
    try {
      const job = await startJob(grant);
      receive(job);
      if (test) setTestId(job.id);
    } catch (reason) {
      setError(explain(reason));
    } finally {
      setBusy(false);
    }
  }
  if (blocked) return <p role="status">See External activity for this {test ? "test" : "page"}.</p>;
  if (missing) return <Credentials onSaved={() => setMissing(false)} />;
  return <div className="invitation">
    {preview ? <>
      <p role="status">{preview.scope.kind === "ocr"
        ? "Only page " + preview.scope.page + " goes to Sarvam Vision. Uses API credits. Only the rendered image is sent."
        : "Send a fixed test prompt to Sarvam. No document content leaves this device. May use API credits."}</p>
      {prior.some(job => job.state === "uncertain") && <p>May already have been charged. This is a new request.</p>}
      <button className="solid" disabled={busy} onClick={() => confirm(preview.grantId)}>
        {test ? "Send test" : "Send page"}
      </button>
      <button onClick={() => setPreview(undefined)}>Back</button>
    </> : <button disabled={busy} onClick={review}>
      {test ? "Test connection · may use credits" : "Extract with Sarvam Vision"}
    </button>}
    {error && <p role="alert">{error}</p>}
  </div>;
}

export function Credentials({onSaved}: {onSaved?: () => void}) {
  const {jobs, testId, setTestId} = useActivity();
  const test = jobs.find(job => job.id === testId);
  const [state, setState] = useState<"checking" | "saved" | "missing" | "locked">("checking");
  const [message, setMessage] = useState("");
  const [busy, setBusy] = useState(false);
  const generation = useRef(0);
  async function check() {
    const id = ++generation.current;
    setState("checking");
    try {
      const saved = await connected();
      if (id === generation.current) setState(saved ? "saved" : "missing");
    } catch {
      if (id === generation.current) setState("locked");
    }
  }
  useEffect(() => { void check(); }, []);
  async function change(remove: boolean) {
    setBusy(true);
    setMessage("");
    try {
      if (remove) {
        await disconnect();
        setTestId("");
      } else if (await connect()) setTestId("");
      else setMessage("Cancelled. Your key is unchanged.");
    } catch {
      setMessage("Could not update the key. Check the key format and unlock your keyring.");
    } finally {
      await check();
      setBusy(false);
    }
  }
  const saved = state === "saved";
  return <div className="credentials">
    <strong>Sarvam</strong>
    <p role="status">{{checking: "Checking local keyring…", saved: test?.state === "completed"
        ? "Key saved · connection tested" : test ? "Key saved · test " + test.state : "Key saved · untested",
      missing: "No key saved", locked: "Keyring locked or unavailable"}[state]}</p>
    <p>Read Directly works without a key. Saving a key in the system keyring makes no API request.</p>
    {state === "locked" ? <button onClick={check}>Check again</button> :
      state !== "checking" && <>
        <button disabled={busy} onClick={() => change(false)}>{saved ? "Replace" : "Connect"}</button>
        {saved && <button disabled={busy} onClick={() => change(true)}>Remove</button>}
        {saved && !busy && (onSaved ? <button onClick={onSaved}>Review page</button> :
          <Invitation request={{kind:"test"}} />)}
      </>}
    {message && <p role="status">{message}</p>}
  </div>;
}
