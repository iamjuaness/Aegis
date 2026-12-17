import { Lang, LANGS } from "../i18n";
import { Channel } from "../ipc";
import { useStore, useT } from "../store";

export function Settings() {
  const { info, channel, update, status, setChannel, setLang, install } = useStore();
  const { t, lang } = useT();
  const s = t.settings;
  const os = info ? `${info.os.version || info.os.os} (${info.os.arch})` : "";
  return (
    <>
      <h2>{s.title}</h2>
      <p>{info && s.about(info.version, os, info.model_version)}</p>
      <p>
        <label>
          {s.language}{" "}
          <select value={lang} onChange={(e) => setLang(e.target.value as Lang)}>
            {LANGS.map(([code, name]) => (
              <option key={code} value={code}>
                {name}
              </option>
            ))}
          </select>
        </label>
      </p>
      <p>
        <label>
          {s.channel}{" "}
          <select value={channel} onChange={(e) => setChannel(e.target.value as Channel)}>
            <option value="stable">{s.stable}</option>
            <option value="beta">Beta</option>
            <option value="alpha">Alpha</option>
          </select>
        </label>
      </p>
      {update && (
        <p>
          {s.newVersion(update.version)} <button onClick={install}>{s.install}</button>
        </p>
      )}
      {status && <p>{status}</p>}
    </>
  );
}
