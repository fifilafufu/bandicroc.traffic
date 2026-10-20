import { useTranslation } from "react-i18next";
import { SegmentedControl } from "./SegmentedControl";
import { setThemeMode, useThemeMode } from "./theme";

export function ThemeSwitch() {
  const { t } = useTranslation();
  return (
    <SegmentedControl
      label={t("theme.switchLabel")}
      value={useThemeMode()}
      onChange={setThemeMode}
      options={[
        { value: "system", label: t("theme.system"), title: t("theme.systemHint") },
        { value: "light", label: t("theme.light") },
        { value: "dark", label: t("theme.dark") },
      ]}
    />
  );
}
