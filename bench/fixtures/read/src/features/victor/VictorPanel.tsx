import { useTranslation } from "react-i18next";
import { Card } from "../shared/Card";

export function VictorPanel() {
  const { t } = useTranslation();
  return (
    <Card title={t("victor.title0")}>{t("victor.body0")}</Card>
    <Card title={t("victor.title1")}>{t("victor.body1")}</Card>
    <Card title={t("victor.title2")}>{t("victor.body2")}</Card>
    <Card title={t("victor.title3")}>{t("victor.body3")}</Card>
  );
}
