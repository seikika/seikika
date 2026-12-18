// Small fictional reports, including an unavailable publisher. The portfolio
// replay separately checks the generated CNCF and Apache snapshots.
const check = {
  kind:"Service", title:"Publish test instructions", levels:["ready"],
  description:"Show contributors how to run tests.", appliesTo:"entity.tests != 'unknown'",
  rules:{ documented:{ level:"ready", basis:"measured", check:"entity.tests == 'yes'", fix:"Link the test command." } },
};
function publisher(key:string, title:string, state:string) {
  const id = "service:"+key;
  const instructions = state === "skipped" ? {level:"skipped"} : {
    level:state === "pass" ? "ready" : "none",
    rules:state === "unknown" ? {} : { documented:state },
    evidence:{documented:["README.md"]},
  };
  const extra = key === "garden";
  return { key,title,report:{
    portal:title, snapshot:2, catalog:{Service:[id]},
    kinds:{Service:{fields:{tools:{type:"list",items:"string",description:"Names observed in the contributor guide."}}}},
    entities:{[id]:{fields:{title,tools:["go test"],guide:["go test · Runs package tests."],
      tests:state === "pass" ? "yes" : state === "fail" ? "no" : "unknown"}}},
    scorecards:{instructions:check,...(extra ? {owner:{...check,title:"List a maintainer", appliesTo:"true",
      rules:{named:{level:"ready",basis:"measured",check:"entity.owner != ''"}}}} : {})},
    scores:{instructions:{[id]:instructions},...(extra ? {owner:{[id]:{level:"none",rules:{named:"fail"}}}} : {})},
  }};
}
export const publications = {
  portal:"Community services", catalog:{},scorecards:{},scores:{},
  children:[
    {...publisher("garden","Garden","pass"),
      source:{status:"stale",asOf:"2026-10-01T08:00:00Z",acceptedAt:"2026-11-02T08:00:00Z",maxStaleness:"7d"},
      commit:"ab21ce702968ed45c90123c39e240e158773e48c"},
    publisher("harbor","Harbor","skipped"),publisher("stream","Stream","fail"),
    publisher("east","East","unknown"),publisher("west","West","pass"),
    {key:"missing",title:"Unavailable service",error:"No snapshot published."},
  ],
};
