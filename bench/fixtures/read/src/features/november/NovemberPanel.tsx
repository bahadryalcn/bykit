import { useTranslation } from "react-i18next";
import { Card } from "../shared/Card";

export function NovemberPanel() {
  const { t } = useTranslation();
  return (
    <Card title={t("november.title0")}>{t("november.body0")}</Card>
    <Card title={t("november.title1")}>{t("november.body1")}</Card>
    <Card title={t("november.title2")}>{t("november.body2")}</Card>
    <Card title={t("november.title3")}>{t("november.body3")}</Card>
  );
}
