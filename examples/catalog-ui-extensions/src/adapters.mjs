import { createElement } from "react";
import { createRoot } from "react-dom/client";
import { flushSync as flushReact } from "react-dom";
import { mount, unmount, flushSync as flushSvelte } from "svelte";
import { createApp } from "vue";

// Each adapter gives its framework ownership of the mount container until the host aborts.
export const reactComponent = Component => (element, props, signal) => {
  const root = createRoot(element);
  signal.addEventListener("abort", () => root.unmount(), { once: true });
  flushReact(() => root.render(createElement(Component, props)));
};

export const svelteComponent = Component => (target, props, signal) => {
  const instance = mount(Component, { target, props });
  signal.addEventListener("abort", () => { void unmount(instance); }, { once: true });
  flushSvelte();
};

export const vueComponent = Component => (element, props, signal) => {
  const app = createApp(Component, props);
  signal.addEventListener("abort", () => app.unmount(), { once: true });
  app.mount(element);
};
