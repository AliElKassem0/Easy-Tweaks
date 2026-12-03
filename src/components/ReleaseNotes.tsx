import type { ReactNode } from "react";
import { openLink } from "../api";

// Renders the little bit of Markdown release notes use: ### headings, "- " lists, **bold**,
// `code` and [links](https://...). It builds React elements instead of setting innerHTML,
// so text from a release can never inject HTML or scripts into the app.
function inline(text: string): ReactNode[] {
  const out: ReactNode[] = [];
  const re = /\*\*(.+?)\*\*|`(.+?)`|\[(.+?)\]\((https?:\/\/[^\s)]+)\)|(https?:\/\/\S+)/g;
  let last = 0;
  let m: RegExpExecArray | null;
  while ((m = re.exec(text))) {
    if (m.index > last) out.push(text.slice(last, m.index));
    const [, bold, code, label, href, bare] = m;
    if (bold) out.push(<b key={m.index}>{bold}</b>);
    else if (code) out.push(<code key={m.index}>{code}</code>);
    else {
      const url = href ?? bare;
      out.push(
        <a key={m.index} href={url} onClick={(e) => { e.preventDefault(); openLink(url); }}>
          {label ?? url}
        </a>,
      );
    }
    last = m.index + m[0].length;
  }
  if (last < text.length) out.push(text.slice(last));
  return out;
}

export function ReleaseNotes({ text }: { text: string }) {
  const blocks: ReactNode[] = [];
  let list: ReactNode[] = [];
  const flush = () => {
    if (list.length) blocks.push(<ul key={`ul${blocks.length}`}>{list}</ul>);
    list = [];
  };
  text.split(/\r?\n/).forEach((raw, i) => {
    const line = raw.trim();
    if (!line) return flush();
    const heading = line.match(/^#{1,4}\s+(.*)/);
    const item = line.match(/^[-*]\s+(.*)/);
    if (heading) {
      flush();
      blocks.push(<h4 key={i}>{inline(heading[1])}</h4>);
    } else if (item) {
      list.push(<li key={i}>{inline(item[1])}</li>);
    } else {
      flush();
      blocks.push(<p key={i}>{inline(line)}</p>);
    }
  });
  flush();
  return <div className="notes">{blocks}</div>;
}
