-- Banco de demonstração para desenvolvimento e testes de integração.
-- demo_owner: pode escrever (o app deve avisar). demo_reader: só SELECT.

CREATE USER IF NOT EXISTS 'demo_owner'@'%' IDENTIFIED BY 'demo_owner';
CREATE USER IF NOT EXISTS 'demo_reader'@'%' IDENTIFIED BY 'demo_reader';
GRANT ALL PRIVILEGES ON graphlab_demo.* TO 'demo_owner'@'%';
GRANT SELECT ON graphlab_demo.* TO 'demo_reader'@'%';
FLUSH PRIVILEGES;

USE graphlab_demo;

CREATE TABLE clientes (
  id     INT AUTO_INCREMENT PRIMARY KEY,
  nome   VARCHAR(100) NOT NULL,
  cidade VARCHAR(100) NOT NULL
);

INSERT INTO clientes (nome, cidade)
WITH RECURSIVE seq (i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM seq WHERE i < 40)
SELECT CONCAT('Cliente ', i),
       ELT(1 + i % 5, 'São Paulo', 'Rio de Janeiro', 'Belo Horizonte', 'Curitiba', 'Recife')
FROM seq;

CREATE TABLE vendas (
  id         INT AUTO_INCREMENT PRIMARY KEY,
  cliente_id INT NOT NULL,
  cliente    VARCHAR(100) NOT NULL,
  total      DECIMAL(12, 2) NOT NULL,
  pago       BOOLEAN NOT NULL,
  criado_em  DATETIME NOT NULL,
  extra      JSON NOT NULL,
  FOREIGN KEY (cliente_id) REFERENCES clientes (id)
);

SET SESSION cte_max_recursion_depth = 5000;

INSERT INTO vendas (cliente_id, cliente, total, pago, criado_em, extra)
WITH RECURSIVE seq (i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM seq WHERE i < 1500)
SELECT c.id,
       c.nome,
       ROUND(50 + RAND() * 950, 2),
       RAND() > 0.2,
       NOW() - INTERVAL (seq.i * 7) HOUR,
       JSON_OBJECT('canal', ELT(1 + seq.i % 3, 'loja', 'site', 'app'))
FROM seq
JOIN clientes c ON c.id = 1 + seq.i % 40;
