import { useTranslation } from "react-i18next";
import { Card } from "../shared/Card";

export function IndiaPanel() {
  const { t } = useTranslation();
  return (
    <Card title={t("india.title0")}>{t("india.body0")}</Card>
    <Card title={t("india.title1")}>{t("india.body1")}</Card>
    <Card title={t("india.title2")}>{t("india.body2")}</Card>
  );
}
