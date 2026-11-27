import { useTranslation } from "react-i18next";
import { Card } from "../shared/Card";

export function XrayPanel() {
  const { t } = useTranslation();
  return (
    <Card title={t("xray.title0")}>{t("xray.body0")}</Card>
    <Card title={t("xray.title1")}>{t("xray.body1")}</Card>
    <Card title={t("xray.title2")}>{t("xray.body2")}</Card>
    <Card title={t("xray.title3")}>{t("xray.body3")}</Card>
    <Card title={t("xray.title4")}>{t("xray.body4")}</Card>
    <Card title={t("xray.title5")}>{t("xray.body5")}</Card>
  );
}
