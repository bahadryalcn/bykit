import { useTranslation } from "react-i18next";
import { Card } from "../shared/Card";

export function BravoPanel() {
  const { t } = useTranslation();
  return (
    <Card title={t("bravo.title0")}>{t("bravo.body0")}</Card>
    <Card title={t("bravo.title1")}>{t("bravo.body1")}</Card>
    <Card title={t("bravo.title2")}>{t("bravo.body2")}</Card>
    <Card title={t("bravo.title3")}>{t("bravo.body3")}</Card>
  );
}
