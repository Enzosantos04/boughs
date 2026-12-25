import { ActiveSessionProvider } from "./context/ActiveSessionContext";
import { SessionsView } from "./views/SessionsView/SessionsView";

export function App() {
  return (
    <ActiveSessionProvider>
      <SessionsView />
    </ActiveSessionProvider>
  );
}
