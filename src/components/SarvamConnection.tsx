import { useState } from "react";
import type { SarvamConnection } from "../hooks/useSarvamConnection";

const statusLabel = {
  checking: "Checking your system keyring…",
  unavailable: "Keyring unavailable",
  offline: "No key saved",
  saved: "Key saved in system keyring",
  verified: "Connected to Sarvam AI",
};

const busyLabel = {
  check: "Checking your system keyring…",
  connect: "Waiting for your key and checking access…",
  test: "Checking access…",
  disconnect: "Removing key…",
};

export default function Connection({
  connection,
}: {
  connection: SarvamConnection;
}) {
  const { status, saved, pending, run, error, setup, continueReading } =
    connection;
  const [confirm, setConfirm] = useState(false);
  const ready = setup && saved;
  return (
    <section className="settings-section connection" aria-label="Sarvam AI">
      <div className="section-heading-row">
        <h2 className="section-label">Sarvam AI</h2>
        <span className="connection-state" role="status">
          {pending ? busyLabel[pending] : statusLabel[status]}
        </span>
      </div>
      {confirm ? (
        <>
          <p>
            Remove your Sarvam key from this device? Your books, notes and local
            chats will stay here.
          </p>
          <div className="inline-control-group">
            <button
              className="button-primary"
              onClick={() => {
                setConfirm(false);
                void run("disconnect");
              }}
            >
              Remove key
            </button>
            <button
              className="button-secondary"
              onClick={() => setConfirm(false)}
            >
              Cancel
            </button>
          </div>
        </>
      ) : (
        <>
          {ready ? (
            <p>
              Your key is saved in the system keyring. You can change or remove
              it in Settings.
            </p>
          ) : (
            <p>
              Enter your API subscription key in the secure system prompt.
              GraceRead saves it in your system keyring after a short chat
              request. Connection checks may use a small amount of credit.
            </p>
          )}
          {error && (
            <div className="notice notice-error" role="alert">
              {error}
            </div>
          )}
          <div className="inline-control-group">
            {status === "unavailable" ? (
              <button
                className="button-secondary"
                disabled={!!pending}
                onClick={() => void run("check")}
              >
                Retry keyring
              </button>
            ) : (
              !ready && (
                <button
                  className="button-primary"
                  disabled={!!pending}
                  onClick={() => void run("connect")}
                >
                  {saved ? "Update key" : "Connect"}
                </button>
              )
            )}
            {saved && !setup && (
              <>
                <button
                  className="button-secondary"
                  disabled={!!pending}
                  onClick={() => void run("test")}
                >
                  Test connection
                </button>
                <button
                  className="button-ghost"
                  disabled={!!pending}
                  onClick={() => setConfirm(true)}
                >
                  Remove key
                </button>
              </>
            )}
            {setup && (
              <button
                className={ready ? "button-primary" : "button-ghost"}
                disabled={pending === "connect"}
                onClick={continueReading}
              >
                {ready ? "Continue" : "Read offline"}
              </button>
            )}
          </div>
        </>
      )}
    </section>
  );
}

export function Setup({ connection }: { connection: SarvamConnection }) {
  return (
    <main className="setup">
      <div className="setup-content">
        <div className="sidebar-brand">
          <span className="brand-mark" aria-hidden="true">
            G
          </span>
          <span className="brand-name">GraceRead</span>
        </div>
        {connection.status === "checking" ? (
          <>
            <p role="status">Checking your system keyring…</p>
            <button
              className="button-secondary"
              onClick={connection.continueReading}
            >
              Read offline
            </button>
          </>
        ) : (
          <>
            <h1>Welcome to GraceRead</h1>
            <p>
              Connect to chat about a chapter or explore a passage. You can
              always read and annotate offline, then connect in Settings.
            </p>
            <Connection connection={connection} />
          </>
        )}
      </div>
    </main>
  );
}
