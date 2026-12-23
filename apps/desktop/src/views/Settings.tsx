import { useEffect, useState } from "react";
import { Lang, LANGS } from "../i18n";
import { Channel, ipc } from "../ipc";
import { Theme, useStore, useT } from "../store";
import { Head } from "../ui";

export function Settings() {
  const { info, channel, update, status, theme, setTheme, setChannel, setLang, install } = useStore();
  const { t, lang } = useT();
  const s = t.settings;
  const os = info ? `${info.os.version || info.os.os} (${info.os.arch})` : "";
  // The backend reads it at each start; 30 days when it is not set.
  const [retention, setRetention] = useState("30");
  useEffect(() => {
    ipc.getSetting("quarantine_retention_days").then((v) => v && setRetention(v));
  }, []);
  const saveRetention = (v: string) => {
    setRetention(v);
    ipc.setSetting("quarantine_retention_days", v);
  };
  return (
    <>
      <Head title={s.title} hint={info ? s.about(info.version, os, info.model_version) : undefined} />
      <div className="card form">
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
          {s.theme}{" "}
          <select value={theme} onChange={(e) => setTheme(e.target.value as Theme)}>
            <option value="system">{s.themeSystem}</option>
            <option value="light">{s.themeLight}</option>
            <option value="dark">{s.themeDark}</option>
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
      <p>
        <label>
          {s.retention}{" "}
          <select value={retention} onChange={(e) => saveRetention(e.target.value)}>
            {["7", "30", "90"].map((d) => (
              <option key={d} value={d}>
                {s.days(Number(d))}
              </option>
            ))}
          </select>
        </label>
      </p>
      <p>
        <button onClick={() => ipc.logPath().then((p) => (p ? ipc.reveal(p) : undefined))}>{s.logs}</button>{" "}
        <button onClick={() => useStore.setState({ help: true })}>{s.keys}</button>
      </p>
      </div>
      {update && (
        <p>
          {s.newVersion(update.version)} <button onClick={install}>{s.install}</button>
        </p>
      )}
      {status && <p>{status}</p>}
    </>
  );
}
