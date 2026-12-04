export function track(event) {
  window.dataLayer = window.dataLayer || [];
  window.dataLayer.push({ event, at: Date.now() });
}
