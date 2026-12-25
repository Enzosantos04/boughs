import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { App } from "./App";
import "@xterm/xterm/css/xterm.css";
import "./styles/variables.css";
import "./styles/global.css";

const queryClient = new QueryClient({
  defaultOptions: {
    // O backend é local: não depende de rede, e quem avisa que algo mudou é o Rust.
    queries: { networkMode: "always", staleTime: Infinity, retry: false },
    mutations: { networkMode: "always" },
  },
});

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <QueryClientProvider client={queryClient}>
      <App />
    </QueryClientProvider>
  </StrictMode>,
);
