// A moldura das janelas do instalador. O labwc só arredonda os cantos de cima, então quem desenha a barra de título, a
// sombra e os quatro cantos somos nós, com as medidas das Configurações da Wind. O Calamares não muda: este arquivo entra
// por QT_QPA_GENERIC_PLUGINS e só cuida das janelas dele e das caixas de aviso.
#include <QApplication>
#include <QDialog>
#include <QGenericPlugin>
#include <QIcon>
#include <QMouseEvent>
#include <QPainter>
#include <QPainterPath>
#include <QWidget>
#include <QWindow>

#include <utility>

namespace {
constexpr int Raio = 24, Barra = 38, Botao = 32;
const QMargins Folga(20, 14, 20, 26);  // onde cabe a sombra
const char Nossa[] = "_windos_janela";

// A janela inteira, sem os lados da sombra.
QRect corpo(const QWidget *j) { return j->isMaximized() || j->isFullScreen() ? j->rect() : j->rect().marginsRemoved(Folga); }
int raio(const QWidget *j) { return j->isMaximized() || j->isFullScreen() ? 0 : Raio; }

QPainterPath contorno(const QRectF &r, qreal raio)
{
    QPainterPath c;
    c.addRoundedRect(r, raio, raio);
    return c;
}

class Titulo : public QWidget
{
public:
    explicit Titulo(QWidget *janela) : QWidget(janela)
    {
        setMouseTracking(true);
        setAttribute(Qt::WA_NoSystemBackground);
        // Um aviso só fecha; a janela principal também minimiza e aumenta.
        botoes = qobject_cast<QDialog *>(janela) ? 1 : 3;
    }

protected:
    QRect lugar(int i) const { return QRect(width() - 12 - Botao * (botoes - i), (height() - Botao) / 2, Botao, Botao); }
    int em(const QPoint &p) const
    {
        for (int i = 0; i < botoes; ++i)
            if (lugar(i).contains(p))
                return i;
        return -1;
    }
    void paintEvent(QPaintEvent *) override
    {
        QPainter p(this);
        p.setRenderHint(QPainter::Antialiasing);
        const QWidget *j = window();
        if (botoes == 3)
            j->windowIcon().paint(&p, QRect(14, (height() - 22) / 2, 22, 22));
        QFont letra("Inter");
        letra.setPixelSize(14);
        letra.setHintingPreference(QFont::PreferNoHinting);
        p.setFont(letra);
        p.setPen(QColor("#f1f1f4"));
        const int lado = 12 + Botao * botoes + 8;
        p.drawText(rect().adjusted(lado, 0, -lado, 0), Qt::AlignCenter, p.fontMetrics().elidedText(j->windowTitle(), Qt::ElideRight, width() - 2 * lado));
        for (int i = 0; i < botoes; ++i) {
            const QRectF b = lugar(i);
            if (i == sobre) {
                p.setPen(Qt::NoPen);
                p.setBrush(QColor("#26262a"));
                p.drawEllipse(b.adjusted(2, 2, -2, -2));
            }
            p.setPen(QPen(QColor("#f1f1f4"), 1.6, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
            p.setBrush(Qt::NoBrush);
            const QPointF c = b.center();
            const int qual = botoes == 1 ? 2 : i;
            if (qual == 0) {
                p.drawLine(c + QPointF(-4.5, 0), c + QPointF(4.5, 0));
            } else if (qual == 1) {
                p.drawRoundedRect(QRectF(c.x() - 4.5, c.y() - 4.5, 9, 9), 1.5, 1.5);
            } else {
                p.drawLine(c + QPointF(-4.5, -4.5), c + QPointF(4.5, 4.5));
                p.drawLine(c + QPointF(4.5, -4.5), c + QPointF(-4.5, 4.5));
            }
        }
    }
    void mouseMoveEvent(QMouseEvent *e) override { marcar(em(e->position().toPoint())); }
    void leaveEvent(QEvent *) override { marcar(-1); }
    void mousePressEvent(QMouseEvent *e) override
    {
        if (e->button() != Qt::LeftButton)
            return;
        apertado = em(e->position().toPoint());
        if (apertado < 0 && window()->windowHandle())
            window()->windowHandle()->startSystemMove();
    }
    void mouseReleaseEvent(QMouseEvent *e) override
    {
        const int i = em(e->position().toPoint());
        if (i < 0 || i != std::exchange(apertado, -1))
            return;
        if (botoes == 1 || i == 2)
            window()->close();
        else if (i == 0)
            window()->showMinimized();
        else
            aumentar();
    }
    void mouseDoubleClickEvent(QMouseEvent *e) override
    {
        if (botoes == 3 && em(e->position().toPoint()) < 0)
            aumentar();
    }

private:
    void aumentar() { window()->isMaximized() ? window()->showNormal() : window()->showMaximized(); }
    void marcar(int i)
    {
        if (i != sobre) {
            sobre = i;
            update();
        }
    }
    int botoes, sobre = -1, apertado = -1;
};

// Fica por cima de tudo: corta os quatro cantos do que as telas pintaram e desenha a linha de fora.
class Cantos : public QWidget
{
public:
    explicit Cantos(QWidget *janela) : QWidget(janela)
    {
        setAttribute(Qt::WA_TransparentForMouseEvents);
        setAttribute(Qt::WA_NoSystemBackground);
    }
    static void sombra(QPainter &p, const QRectF &r)
    {
        // Sombra leve como a das Configurações, em camadas que se somam.
        p.setPen(Qt::NoPen);
        constexpr int Camadas = 12;
        for (int i = Camadas; i > 0; --i) {
            const qreal perto = 1.0 - qreal(i) / Camadas;
            p.setBrush(QColor(0, 0, 0, int(1 + 1.6 * perto * perto)));
            p.drawPath(contorno(r.translated(0, 4).adjusted(-i, -i, i, i), Raio + i));
        }
    }

protected:
    void paintEvent(QPaintEvent *) override
    {
        const int curva = raio(window());
        if (!curva)
            return;
        const QRectF r = corpo(window());
        QPainter p(this);
        p.setRenderHint(QPainter::Antialiasing);
        QPainterPath fora;
        fora.addRect(rect());
        const QPainterPath dentro = contorno(r, curva);
        const qreal c = curva;
        for (const QPointF &q : {r.topLeft(), r.topRight() - QPointF(c, 0), r.bottomLeft() - QPointF(0, c), r.bottomRight() - QPointF(c, c)}) {
            p.save();
            p.setClipRect(QRectF(q, QSizeF(c, c)));
            p.setCompositionMode(QPainter::CompositionMode_DestinationOut);
            p.fillPath(fora.subtracted(dentro), Qt::black);
            p.setCompositionMode(QPainter::CompositionMode_DestinationOver);
            sombra(p, r);
            p.restore();
        }
        p.setPen(QPen(QColor(255, 255, 255, 36), 1));
        p.setBrush(Qt::NoBrush);
        p.drawPath(contorno(r.adjusted(0.5, 0.5, -0.5, -0.5), c - 0.5));
    }
};

}  // namespace

class Janelas : public QObject
{
    Q_OBJECT
public:
    using QObject::QObject;

    bool eventFilter(QObject *o, QEvent *e) override
    {
        switch (e->type()) {
        case QEvent::WindowTitleChange:
        case QEvent::Polish:
        case QEvent::Paint:
        case QEvent::Resize:
        case QEvent::WindowStateChange:
        case QEvent::ChildAdded:
        case QEvent::MouseMove:
        case QEvent::MouseButtonPress:
        case QEvent::Show:
            break;
        default:
            return false;
        }
        auto *j = qobject_cast<QWidget *>(o);
        if (!j || !j->isWindow())
            return false;
        // Só a janela principal usa a moldura própria. As caixas nativas do Calamares
        // têm layouts e tamanhos fixos; acrescentar margens e barra nelas corta os controles.
        // Deixe o compositor decorar esses diálogos e preserve o tamanho calculado pelo Qt.
        // O nome chega antes de a janela existir: é a hora de pedir que ela venha sem moldura e com transparência.
        if (e->type() == QEvent::WindowTitleChange && !j->property(Nossa).isValid() && !j->testAttribute(Qt::WA_WState_Created)
            && j->inherits("CalamaresWindow") && !qobject_cast<QDialog *>(j)) {
            j->setProperty(Nossa, false);
            j->setWindowFlag(Qt::FramelessWindowHint);
            j->setAttribute(Qt::WA_TranslucentBackground);
            return false;
        }
        if (!j->property(Nossa).isValid())
            return false;
        auto *titulo = j->findChild<QWidget *>("windos-titulo", Qt::FindDirectChildrenOnly);
        auto *cantos = j->findChild<QWidget *>("windos-cantos", Qt::FindDirectChildrenOnly);
        switch (e->type()) {
        case QEvent::Polish:
            if (!titulo) {
                titulo = new Titulo(j);
                titulo->setObjectName("windos-titulo");
                cantos = new Cantos(j);
                cantos->setObjectName("windos-cantos");
                j->setMouseTracking(true);
                const QSize miolo = j->size();
                margens(j);
                j->setMinimumSize(j->minimumSize().grownBy(j->contentsMargins()));
                if (!qobject_cast<QDialog *>(j))
                    j->resize(miolo.grownBy(j->contentsMargins()));
            }
            break;
        case QEvent::WindowTitleChange:
            if (titulo)
                titulo->update();
            break;
        case QEvent::Paint: {
            QPainter p(j);
            p.setRenderHint(QPainter::Antialiasing);
            p.setCompositionMode(QPainter::CompositionMode_Source);
            p.fillRect(j->rect(), Qt::transparent);
            p.setCompositionMode(QPainter::CompositionMode_SourceOver);
            const QRectF r = corpo(j);
            if (raio(j))
                Cantos::sombra(p, r);
            p.fillPath(contorno(r, raio(j)), QColor("#000000"));
            return true;
        }
        case QEvent::WindowStateChange:
        case QEvent::Show:
        case QEvent::Resize:
            if (titulo) {
                margens(j);
                const QRect r = corpo(j);
                titulo->setGeometry(r.x(), r.y(), r.width(), Barra);
                cantos->setGeometry(j->rect());
                titulo->raise();
                cantos->raise();
                j->update();
            }
            break;
        case QEvent::ChildAdded:
            if (cantos)
                QMetaObject::invokeMethod(cantos, &QWidget::raise, Qt::QueuedConnection);
            break;
        case QEvent::MouseMove:
        case QEvent::MouseButtonPress: {
            // As bordas, do lado de fora do corpo, mudam o tamanho.
            auto *m = static_cast<QMouseEvent *>(e);
            Qt::Edges b;
            if (raio(j) && !qobject_cast<QDialog *>(j)) {
                const QRect r = corpo(j).adjusted(4, 4, -4, -4);
                const QPoint q = m->position().toPoint();
                b.setFlag(Qt::LeftEdge, q.x() < r.left());
                b.setFlag(Qt::RightEdge, q.x() > r.right());
                b.setFlag(Qt::TopEdge, q.y() < r.top());
                b.setFlag(Qt::BottomEdge, q.y() > r.bottom());
            }
            if (e->type() == QEvent::MouseButtonPress) {
                if (b && m->button() == Qt::LeftButton && j->windowHandle())
                    j->windowHandle()->startSystemResize(b);
            } else if (!b) {
                j->unsetCursor();
            } else {
                const bool deitado = b & (Qt::LeftEdge | Qt::RightEdge), empe = b & (Qt::TopEdge | Qt::BottomEdge);
                const bool subindo = b == (Qt::LeftEdge | Qt::BottomEdge) || b == (Qt::RightEdge | Qt::TopEdge);
                j->setCursor(deitado && empe ? (subindo ? Qt::SizeBDiagCursor : Qt::SizeFDiagCursor) : deitado ? Qt::SizeHorCursor : Qt::SizeVerCursor);
            }
            break;
        }
        default:
            break;
        }
        return false;
    }

private:
    static void margens(QWidget *j)
    {
        QMargins m = raio(j) ? Folga : QMargins();
        m.setTop(m.top() + Barra);
        if (j->contentsMargins() != m)
            j->setContentsMargins(m);
    }
};

class Entrada : public QGenericPlugin
{
    Q_OBJECT
    Q_PLUGIN_METADATA(IID QGenericPluginFactoryInterface_iid FILE "janela.json")
public:
    QObject *create(const QString &nome, const QString &) override
    {
        if (nome.compare(QLatin1String("windosjanela"), Qt::CaseInsensitive))
            return nullptr;
        auto *j = new Janelas(qApp);
        qApp->installEventFilter(j);
        return j;
    }
};

#include "janela.moc"
