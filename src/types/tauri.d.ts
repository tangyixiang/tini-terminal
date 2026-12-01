declare global {
  interface Window {
    __TAURI_INTERNALS__?: any;
  }
  const __APP_VERSION__: string;
}

export {};
