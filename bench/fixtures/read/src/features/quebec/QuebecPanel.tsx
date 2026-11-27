import { useTranslation } from "react-i18next";
import { Card } from "../shared/Card";

export function QuebecPanel() {
  const { t } = useTranslation();
  return (
    <Card title={t("quebec.title0")}>{t("quebec.body0")}</Card>
    <Card title={t("quebec.title1")}>{t("quebec.body1")}</Card>
    <Card title={t("quebec.title2")}>{t("quebec.body2")}</Card>
  );
}
