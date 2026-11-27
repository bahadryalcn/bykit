import { useTranslation } from "react-i18next";
import { Card } from "../shared/Card";

export function CharliePanel() {
  const { t } = useTranslation();
  return (
    <Card title={t("charlie.title0")}>{t("charlie.body0")}</Card>
    <Card title={t("charlie.title1")}>{t("charlie.body1")}</Card>
    <Card title={t("charlie.title2")}>{t("charlie.body2")}</Card>
    <Card title={t("charlie.title3")}>{t("charlie.body3")}</Card>
    <Card title={t("charlie.title4")}>{t("charlie.body4")}</Card>
  );
}
