import { useTranslation } from "react-i18next";
import { Card } from "../shared/Card";

export function GolfPanel() {
  const { t } = useTranslation();
  return (
    <Card title={t("golf.title0")}>{t("golf.body0")}</Card>
    <Card title={t("golf.title1")}>{t("golf.body1")}</Card>
    <Card title={t("golf.title2")}>{t("golf.body2")}</Card>
    <Card title={t("golf.title3")}>{t("golf.body3")}</Card>
    <Card title={t("golf.title4")}>{t("golf.body4")}</Card>
  );
}
