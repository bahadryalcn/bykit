import { useTranslation } from "react-i18next";
import { Card } from "../shared/Card";

export function PapaPanel() {
  const { t } = useTranslation();
  return (
    <Card title={t("papa.title0")}>{t("papa.body0")}</Card>
    <Card title={t("papa.title1")}>{t("papa.body1")}</Card>
    <Card title={t("papa.title2")}>{t("papa.body2")}</Card>
    <Card title={t("papa.title3")}>{t("papa.body3")}</Card>
    <Card title={t("papa.title4")}>{t("papa.body4")}</Card>
    <Card title={t("papa.title5")}>{t("papa.body5")}</Card>
  );
}
