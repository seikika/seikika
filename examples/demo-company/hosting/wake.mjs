/** Ask until the portal is ready. False when it isn't after `patience` milliseconds. */
export async function wake(ask, { patience = 8_000, pause = 250, now = Date.now } = {}) {
  const deadline = now() + patience;
  while (now() < deadline) {
    const response = await ask().catch(() => undefined);
    await response?.body?.cancel();
    if (response?.ok) return true;
    await new Promise((resolve) => setTimeout(resolve, pause));
  }
  return false;
}
