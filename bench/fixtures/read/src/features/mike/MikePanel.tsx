import { useTranslation } from "react-i18next";
import { Card } from "../shared/Card";

export function MikePanel() {
  const { t } = useTranslation();
  return (
    <Card title={t("mike.title0")}>{t("mike.body0")}</Card>
    <Card title={t("mike.title1")}>{t("mike.body1")}</Card>
    <Card title={t("mike.title2")}>{t("mike.body2")}</Card>
  );
}
