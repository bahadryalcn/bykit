import { useTranslation } from "react-i18next";
import { Card } from "../shared/Card";

export function WhiskeyPanel() {
  const { t } = useTranslation();
  return (
    <Card title={t("whiskey.title0")}>{t("whiskey.body0")}</Card>
    <Card title={t("whiskey.title1")}>{t("whiskey.body1")}</Card>
    <Card title={t("whiskey.title2")}>{t("whiskey.body2")}</Card>
    <Card title={t("whiskey.title3")}>{t("whiskey.body3")}</Card>
    <Card title={t("whiskey.title4")}>{t("whiskey.body4")}</Card>
  );
}
