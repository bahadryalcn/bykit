import { useTranslation } from "react-i18next";
import { Card } from "../shared/Card";

export function UniformPanel() {
  const { t } = useTranslation();
  return (
    <Card title={t("uniform.title0")}>{t("uniform.body0")}</Card>
    <Card title={t("uniform.title1")}>{t("uniform.body1")}</Card>
    <Card title={t("uniform.title2")}>{t("uniform.body2")}</Card>
  );
}
