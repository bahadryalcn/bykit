import { useTranslation } from "react-i18next";
import { Card } from "../shared/Card";

export function RomeoPanel() {
  const { t } = useTranslation();
  return (
    <Card title={t("romeo.title0")}>{t("romeo.body0")}</Card>
    <Card title={t("romeo.title1")}>{t("romeo.body1")}</Card>
    <Card title={t("romeo.title2")}>{t("romeo.body2")}</Card>
    <Card title={t("romeo.title3")}>{t("romeo.body3")}</Card>
  );
}
