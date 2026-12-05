import axios from 'axios';

export function Chart({ metric }) {
  const [rows, setRows] = React.useState([]);
  axios.get(`/api/metrics/${metric}`).then((r) => setRows(r.data));
  return <table>{rows.map((r) => <tr key={r.t}><td>{r.v}</td></tr>)}</table>;
}
