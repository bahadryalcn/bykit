import { useTranslation } from "react-i18next";
import { Card } from "../shared/Card";

export function EchoPanel() {
  const { t } = useTranslation();
  return (
    <Card title={t("echo.title0")}>{t("echo.body0")}</Card>
    <Card title={t("echo.title1")}>{t("echo.body1")}</Card>
    <Card title={t("echo.title2")}>{t("echo.body2")}</Card>
  );
}
