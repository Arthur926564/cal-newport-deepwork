import { ErrorNote, Page } from "../components/Page";
import { LogForm } from "../components/session/LogForm";
import { RecentSessions } from "../components/session/RecentSessions";
import { RunningSession } from "../components/session/RunningSession";
import { StartForm } from "../components/session/StartForm";
import { api } from "../lib/api";
import { useChanged } from "../lib/useChanged";
import { useQuery } from "../lib/useQuery";
import type { SessionState } from "../lib/useSessionState";

export interface FocusRequests {
  /** Bumped when the tray or a shortcut asks to start a session. */
  startSignal: number;
  endRequested: boolean;
  clearEndRequest: () => void;
}

export function Focus({ sessions, requests }: { sessions: SessionState; requests: FocusRequests }) {
  const settings = useQuery(api.getSettings);
  const recent = useQuery(() => api.recentSessions(8));
  useChanged(["sessions"], recent.reload);

  const { open, awaitingLog } = sessions;
  if (!sessions.loaded || !settings.data) return <ErrorNote message={sessions.error} />;

  if (open) {
    return (
      <RunningSession
        open={open}
        endRequested={requests.endRequested}
        onEndRequestSeen={requests.clearEndRequest}
        controls={{
          toggle: () =>
            open.session.status === "paused" ? api.resumeSession() : api.pauseSession(),
          end: (abandoned) => {
            requests.clearEndRequest();
            return api.endSession(abandoned);
          },
          distraction: () => api.recordDistraction(),
          mini: () => api.toggleMini(),
        }}
      />
    );
  }

  const toLog = awaitingLog[0];
  return (
    <Page title={toLog ? "Log your session" : "Start a deep session"}>
      <ErrorNote message={sessions.error} />
      {toLog ? (
        <LogForm
          key={toLog.session.id}
          ended={toLog}
          onLog={(entry) => api.logSession(toLog.session.id, entry)}
        />
      ) : (
        <StartForm
          defaultMinutes={Number(settings.data.defaultSessionMinutes)}
          focusSignal={requests.startSignal}
          onStart={api.startSession}
        />
      )}
      <h2 className="mt-12 mb-3">Recent sessions</h2>
      <RecentSessions sessions={recent.data ?? []} />
    </Page>
  );
}
