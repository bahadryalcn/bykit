import { useTranslation } from "react-i18next";
import { Card } from "../shared/Card";

export function YankeePanel() {
  const { t } = useTranslation();
  return (
    <Card title={t("yankee.title0")}>{t("yankee.body0")}</Card>
    <Card title={t("yankee.title1")}>{t("yankee.body1")}</Card>
    <Card title={t("yankee.title2")}>{t("yankee.body2")}</Card>
  );
}
