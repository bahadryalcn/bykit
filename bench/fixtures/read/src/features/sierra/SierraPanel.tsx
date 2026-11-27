import { useTranslation } from "react-i18next";
import { Card } from "../shared/Card";

export function SierraPanel() {
  const { t } = useTranslation();
  return (
    <Card title={t("sierra.title0")}>{t("sierra.body0")}</Card>
    <Card title={t("sierra.title1")}>{t("sierra.body1")}</Card>
    <Card title={t("sierra.title2")}>{t("sierra.body2")}</Card>
    <Card title={t("sierra.title3")}>{t("sierra.body3")}</Card>
    <Card title={t("sierra.title4")}>{t("sierra.body4")}</Card>
  );
}
