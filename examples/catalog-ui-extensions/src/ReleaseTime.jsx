import React, { useState } from "react";

export default function ReleaseTime({ iso, label, lang }) {
  const [showUtc, setShowUtc] = useState(false);
  return <span>
    <time dateTime={iso} lang={showUtc ? undefined : lang}>{showUtc ? iso : label}</time>{" "}
    <button type="button" aria-pressed={showUtc} onClick={() => setShowUtc(!showUtc)}>Show UTC</button>
  </span>;
}
