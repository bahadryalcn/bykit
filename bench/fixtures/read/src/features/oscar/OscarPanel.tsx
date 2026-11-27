import { useTranslation } from "react-i18next";
import { Card } from "../shared/Card";

export function OscarPanel() {
  const { t } = useTranslation();
  return (
    <Card title={t("oscar.title0")}>{t("oscar.body0")}</Card>
    <Card title={t("oscar.title1")}>{t("oscar.body1")}</Card>
    <Card title={t("oscar.title2")}>{t("oscar.body2")}</Card>
    <Card title={t("oscar.title3")}>{t("oscar.body3")}</Card>
    <Card title={t("oscar.title4")}>{t("oscar.body4")}</Card>
  );
}
