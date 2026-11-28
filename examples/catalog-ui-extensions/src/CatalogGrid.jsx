import React from "react";

export default function CatalogGrid() {
  return <>
    <div className="summary-grid"><slot name="context" /><slot name="actions" /></div>
    <div className="detail-grid"><slot name="facts" /><slot name="scores" /></div>
  </>;
}
