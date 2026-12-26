import { useEffect, useState } from "react";
import {
  connect,
  disconnect,
  hasSavedKey,
  sarvamError,
  testConnection,
} from "../services/sarvam";

const SKIP = "graceread:skip-setup";

function skipSetup() {
  try {
    return localStorage.getItem(SKIP) === "yes";
  } catch {
    return false;
  }
}

type Status = "checking" | "unavailable" | "offline" | "saved" | "verified";
type Action = "check" | "connect" | "test" | "disconnect";

export function useSarvamConnection() {
  const [setup, setSetup] = useState(() => !skipSetup());
  const [status, setStatus] = useState<Status>("checking");
  const [pending, setPending] = useState<Action | null>("check");
  const [error, setError] = useState("");

  useEffect(() => {
    let cancelled = false;
    hasSavedKey()
      .then((saved) => {
        if (cancelled) return;
        setStatus(saved ? "saved" : "offline");
        if (saved) setSetup(false);
      })
      .catch((reason) => {
        if (cancelled) return;
        setStatus("unavailable");
        setError(sarvamError(reason));
      })
      .finally(() => {
        if (!cancelled) setPending(null);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  function continueReading() {
    if (status !== "verified") {
      try {
        localStorage.setItem(SKIP, "yes");
      } catch {
        // The reader stays available even if preferences cannot be persisted.
      }
    }
    setSetup(false);
  }

  async function run(action: Action) {
    if (pending) return;
    setPending(action);
    setError("");
    try {
      switch (action) {
        case "check":
          setStatus((await hasSavedKey()) ? "saved" : "offline");
          break;
        case "connect":
          if (await connect()) setStatus("verified");
          break;
        case "test":
          await testConnection();
          setStatus("verified");
          break;
        case "disconnect":
          await disconnect();
          setStatus("offline");
          break;
      }
    } catch (reason) {
      // Recheck local state after a failed update or an external keyring change.
      try {
        setStatus((await hasSavedKey()) ? "saved" : "offline");
        setError(sarvamError(reason));
      } catch (storageError) {
        setStatus("unavailable");
        setError(sarvamError(storageError));
      }
    } finally {
      setPending(null);
    }
  }

  return {
    setup,
    status,
    pending,
    error,
    run,
    continueReading,
    saved: status === "saved" || status === "verified",
  };
}

export type SarvamConnection = ReturnType<typeof useSarvamConnection>;
