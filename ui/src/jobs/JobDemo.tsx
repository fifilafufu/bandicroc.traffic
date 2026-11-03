import { useTranslation } from "react-i18next";
import { startJob } from "./store";

/** Dev-only buttons for testing background jobs (step 0.5); removed in step G3 (release). */
export function JobDemo() {
  const { t } = useTranslation();
  const start = (kind: string) => startJob("start_demo_job", { kind }, kind);
  return (
    <>
      <h2>{t("demo.heading")}</h2>
      <p className="caption">{t("demo.hint")}</p>
      <div className="demo-buttons">
        <button type="button" onClick={() => start("demoSlow")}>
          {t("demo.startSlow")}
        </button>
        <button type="button" onClick={() => start("demoFail")}>
          {t("demo.startFail")}
        </button>
        <button type="button" onClick={() => start("demoCrash")}>
          {t("demo.startCrash")}
        </button>
      </div>
    </>
  );
}
