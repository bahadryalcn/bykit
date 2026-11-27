import { useTranslation } from "react-i18next";
import { Card } from "../shared/Card";

export function KiloPanel() {
  const { t } = useTranslation();
  return (
    <Card title={t("kilo.title0")}>{t("kilo.body0")}</Card>
    <Card title={t("kilo.title1")}>{t("kilo.body1")}</Card>
    <Card title={t("kilo.title2")}>{t("kilo.body2")}</Card>
    <Card title={t("kilo.title3")}>{t("kilo.body3")}</Card>
    <Card title={t("kilo.title4")}>{t("kilo.body4")}</Card>
  );
}
